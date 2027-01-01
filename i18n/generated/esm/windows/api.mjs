// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

import { FluentBundle, FluentResource } from "../vendor/fluent-bundle/index.js";
import { CATALOGS } from "./catalogs.mjs";

export function cardinal(val) { return { type: "cardinal", value: val }; }
export function integer(val) { return { type: "integer", value: val }; }

const LOCALES = {
  "en-US": { bundleLocale: "en-US", cardinal: "en" },
  "es-419": { bundleLocale: "es-419", cardinal: "one-many" },
  "de": { bundleLocale: "de", cardinal: "en" },
  "it": { bundleLocale: "it", cardinal: "one-many" },
  "te": { bundleLocale: "te", cardinal: "en" },
  "th": { bundleLocale: "th", cardinal: "other" },
  "my": { bundleLocale: "my-u-nu-latn", cardinal: "other" },
  "hi": { bundleLocale: "hi", cardinal: "one-zero" },
  "zh-Hans": { bundleLocale: "zh", cardinal: "other" },
  "fr": { bundleLocale: "fr", cardinal: "one-zero-many" },
  "pt-BR": { bundleLocale: "pt-BR", cardinal: "one-zero-many" },
  "id": { bundleLocale: "id", cardinal: "other" },
  "ja": { bundleLocale: "ja", cardinal: "other" },
  "ko": { bundleLocale: "ko", cardinal: "other" },
  "mr": { bundleLocale: "mr-u-nu-latn", cardinal: "en" },
  "vi": { bundleLocale: "vi", cardinal: "other" },
};

const CATEGORIES = {
  "en": (n) => (n == 1) ? "one" : "other",
  "one-many": (n) => (n == 1) ? "one" : (n != 0 && n % 1000000 == 0) ? "many" : "other",
  "other": (n) => "other",
  "one-zero": (n) => (n == 0 || n == 1) ? "one" : "other",
  "one-zero-many": (n) => (n == 0 || n == 1) ? "one" : (n != 0 && n % 1000000 == 0) ? "many" : "other",
};

const MESSAGES = {
  "windows.about.app": {
    resourceKey: "m77696e646f77732e61626f75742e617070",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.about.dayago": {
    resourceKey: "m77696e646f77732e61626f75742e64617961676f",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.hourago": {
    resourceKey: "m77696e646f77732e61626f75742e686f757261676f",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.journal": {
    resourceKey: "m77696e646f77732e61626f75742e6a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.about.justnow": {
    resourceKey: "m77696e646f77732e61626f75742e6a7573746e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.about.lastseen": {
    resourceKey: "m77696e646f77732e61626f75742e6c6173747365656e",
    formatIntent: "text",
    arguments: [
      { name: "line", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "age", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.line0": {
    resourceKey: "m77696e646f77732e61626f75742e6c696e6530",
    formatIntent: "text",
    arguments: [
      { name: "label", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "version", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.line1": {
    resourceKey: "m77696e646f77732e61626f75742e6c696e6531",
    formatIntent: "text",
    arguments: [
      { name: "label", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "version", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "build", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.line2": {
    resourceKey: "m77696e646f77732e61626f75742e6c696e6532",
    formatIntent: "text",
    arguments: [
      { name: "label", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "version", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "platform", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.line3": {
    resourceKey: "m77696e646f77732e61626f75742e6c696e6533",
    formatIntent: "text",
    arguments: [
      { name: "label", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "version", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "build", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "platform", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.line4": {
    resourceKey: "m77696e646f77732e61626f75742e6c696e6534",
    formatIntent: "text",
    arguments: [
      { name: "label", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "version", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arch", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.line5": {
    resourceKey: "m77696e646f77732e61626f75742e6c696e6535",
    formatIntent: "text",
    arguments: [
      { name: "label", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "version", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "build", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arch", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.line6": {
    resourceKey: "m77696e646f77732e61626f75742e6c696e6536",
    formatIntent: "text",
    arguments: [
      { name: "label", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "version", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "platform", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arch", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.line7": {
    resourceKey: "m77696e646f77732e61626f75742e6c696e6537",
    formatIntent: "text",
    arguments: [
      { name: "label", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "version", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "build", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "platform", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arch", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.minuteago": {
    resourceKey: "m77696e646f77732e61626f75742e6d696e75746561676f",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.about.unknown": {
    resourceKey: "m77696e646f77732e61626f75742e756e6b6e6f776e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.browseall": {
    resourceKey: "m77696e646f77732e6164646d6f72652e62726f777365616c6c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.browsealldesc": {
    resourceKey: "m77696e646f77732e6164646d6f72652e62726f777365616c6c64657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.choosefiles": {
    resourceKey: "m77696e646f77732e6164646d6f72652e63686f6f736566696c6573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.choosefilesdesc": {
    resourceKey: "m77696e646f77732e6164646d6f72652e63686f6f736566696c657364657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.devicesunavailable": {
    resourceKey: "m77696e646f77732e6164646d6f72652e64657669636573756e617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.empty": {
    resourceKey: "m77696e646f77732e6164646d6f72652e656d707479",
    formatIntent: "text",
    arguments: [
      { name: "query", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.addmore.guide": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6775696465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.includesfamily": {
    resourceKey: "m77696e646f77732e6164646d6f72652e696e636c7564657366616d696c79",
    formatIntent: "text",
    arguments: [
      { name: "member", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.addmore.loadingnote": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6c6f6164696e676e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.localaudiodesc": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6c6f63616c617564696f64657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.localbrowsersdesc": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6c6f63616c62726f777365727364657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.localclaudecodedesc": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6c6f63616c636c61756465636f646564657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.localcodexdesc": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6c6f63616c636f64657864657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.localfoldersdesc": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6c6f63616c666f6c6465727364657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.localobsidiandesc": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6c6f63616c6f6273696469616e64657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.localscreendesc": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6c6f63616c73637265656e64657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.localscreenshotsdesc": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6c6f63616c73637265656e73686f747364657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.needsjournal": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6e656564736a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.offlinenote": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6f66666c696e656e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.openfailed": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6f70656e6661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.openimports": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6f70656e696d706f727473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.opensources": {
    resourceKey: "m77696e646f77732e6164646d6f72652e6f70656e736f7572636573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.refusednote": {
    resourceKey: "m77696e646f77732e6164646d6f72652e726566757365646e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.searcharia": {
    resourceKey: "m77696e646f77732e6164646d6f72652e73656172636861726961",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.searchclear": {
    resourceKey: "m77696e646f77732e6164646d6f72652e736561726368636c656172",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.searchplaceholder": {
    resourceKey: "m77696e646f77732e6164646d6f72652e736561726368706c616365686f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.sectionimports": {
    resourceKey: "m77696e646f77732e6164646d6f72652e73656374696f6e696d706f727473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.sectionlocal": {
    resourceKey: "m77696e646f77732e6164646d6f72652e73656374696f6e6c6f63616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.sectionlocalactive": {
    resourceKey: "m77696e646f77732e6164646d6f72652e73656374696f6e6c6f63616c616374697665",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.sectionotherdevices": {
    resourceKey: "m77696e646f77732e6164646d6f72652e73656374696f6e6f7468657264657669636573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.sectionsyncs": {
    resourceKey: "m77696e646f77732e6164646d6f72652e73656374696f6e73796e6373",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.setup": {
    resourceKey: "m77696e646f77732e6164646d6f72652e7365747570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.unpairednote": {
    resourceKey: "m77696e646f77732e6164646d6f72652e756e7061697265646e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.unsupportednote": {
    resourceKey: "m77696e646f77732e6164646d6f72652e756e737570706f727465646e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.addmore.usedon": {
    resourceKey: "m77696e646f77732e6164646d6f72652e757365646f6e",
    formatIntent: "text",
    arguments: [
      { name: "devices", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.agents.automationwarning": {
    resourceKey: "m77696e646f77732e6167656e74732e6175746f6d6174696f6e7761726e696e67",
    formatIntent: "text",
    arguments: [
      { name: "agent", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.agents.checking": {
    resourceKey: "m77696e646f77732e6167656e74732e636865636b696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.agents.checkingdetail": {
    resourceKey: "m77696e646f77732e6167656e74732e636865636b696e6764657461696c",
    formatIntent: "text",
    arguments: [
      { name: "agent", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.agents.choicehelper": {
    resourceKey: "m77696e646f77732e6167656e74732e63686f69636568656c706572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.agents.claudecodebreath": {
    resourceKey: "m77696e646f77732e6167656e74732e636c61756465636f6465627265617468",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.agents.codexbreath": {
    resourceKey: "m77696e646f77732e6167656e74732e636f646578627265617468",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.agents.importing": {
    resourceKey: "m77696e646f77732e6167656e74732e696d706f7274696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.agents.importingdetail": {
    resourceKey: "m77696e646f77732e6167656e74732e696d706f7274696e6764657461696c",
    formatIntent: "text",
    arguments: [
      { name: "agent", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.agents.importonce": {
    resourceKey: "m77696e646f77732e6167656e74732e696d706f72746f6e6365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.agents.keepon": {
    resourceKey: "m77696e646f77732e6167656e74732e6b6565706f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.agents.paused": {
    resourceKey: "m77696e646f77732e6167656e74732e706175736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.agents.staysinjournal": {
    resourceKey: "m77696e646f77732e6167656e74732e7374617973696e6a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.agents.trouble": {
    resourceKey: "m77696e646f77732e6167656e74732e74726f75626c65",
    formatIntent: "text",
    arguments: [
      { name: "agent", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.agents.troublesub": {
    resourceKey: "m77696e646f77732e6167656e74732e74726f75626c65737562",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.agents.turnoff": {
    resourceKey: "m77696e646f77732e6167656e74732e7475726e6f6666",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.agents.waiting": {
    resourceKey: "m77696e646f77732e6167656e74732e77616974696e67",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.audio.enablemics": {
    resourceKey: "m77696e646f77732e617564696f2e656e61626c656d696373",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.audio.micfaultdetail": {
    resourceKey: "m77696e646f77732e617564696f2e6d69636661756c7464657461696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.audio.micfaulttile": {
    resourceKey: "m77696e646f77732e617564696f2e6d69636661756c7474696c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.audio.micsdisabled": {
    resourceKey: "m77696e646f77732e617564696f2e6d69637364697361626c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.audio.soundfaultdetail": {
    resourceKey: "m77696e646f77732e617564696f2e736f756e646661756c7464657461696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.audio.soundfaulttile": {
    resourceKey: "m77696e646f77732e617564696f2e736f756e646661756c7474696c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.browser.discarded": {
    resourceKey: "m77696e646f77732e62726f777365722e646973636172646564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.browser.reopenfailed": {
    resourceKey: "m77696e646f77732e62726f777365722e72656f70656e6661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.browser.storagefailed": {
    resourceKey: "m77696e646f77732e62726f777365722e73746f726167656661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.heading": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.locked": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e6c6f636b6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.on": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e6f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.options": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e6f7074696f6e73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.paused": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e706175736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.pausedunavailable": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e706175736564756e617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.pin": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e70696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.reason": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e726561736f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.retry": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e7265747279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.setup": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e7365747570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.toggle": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e746f67676c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.turnoff": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e7475726e6f6666",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.dashboardlock.unavailable": {
    resourceKey: "m77696e646f77732e64617368626f6172646c6f636b2e756e617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.about.journalunknown": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e61626f75742e6a6f75726e616c756e6b6e6f776e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.about.opensourcelocalfirst": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e61626f75742e6f70656e736f757263656c6f63616c6669727374",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.about.pendingsettingstab": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e61626f75742e70656e64696e6773657474696e6773746162",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.about.setupwelcomebody1": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e61626f75742e736574757077656c636f6d65626f647931",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.about.textcontent": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e61626f75742e74657874636f6e74656e74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.about.textcontent2": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e61626f75742e74657874636f6e74656e7432",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.app.aboutsolstone": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e6170702e61626f7574736f6c73746f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.app.emptytext": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e6170702e656d70747974657874",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.app.frontendorigin": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e6170702e66726f6e74656e646f726967696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.app.justnow": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e6170702e6a7573746e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.app.microphonemodeoff": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e6170702e6d6963726f70686f6e656d6f64656f6666",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.app.notpaired": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e6170702e6e6f74706169726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.app.offlinetitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e6170702e6f66666c696e657469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.app.settingsdiagnosticson": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e6170702e73657474696e6773646961676e6f73746963736f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.app.sourcestitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e6170702e736f75726365737469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.audiosourcesystem": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e617564696f736f7572636573797374656d",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.checkagain": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e636865636b616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.choosedevice": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e63686f6f7365646576696365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.decidingtitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6465636964696e677469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.decisionrefusedbody": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6465636973696f6e72656675736564626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.decisionrefusedtitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6465636973696f6e726566757365647469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.decisionunknownbody": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6465636973696f6e756e6b6e6f776e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.decisionunknowntitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6465636973696f6e756e6b6e6f776e7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.deferchoice": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e646566657263686f696365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.journalmarkconfirmbutton": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6a6f75726e616c6d61726b636f6e6669726d627574746f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.journalmarkconfirmquestion": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6a6f75726e616c6d61726b636f6e6669726d7175657374696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.journalmarkmismatchbutton": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6a6f75726e616c6d61726b6d69736d61746368627574746f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.journalmarkunverifiedcancelbutton": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6a6f75726e616c6d61726b756e766572696669656463616e63656c627574746f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.journalmarkunverifiedcontinuebutton": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6a6f75726e616c6d61726b756e7665726966696564636f6e74696e7565627574746f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.journalmarkunverifiedtitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6a6f75726e616c6d61726b756e76657269666965647469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.keepboth": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6b656570626f7468",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.listunavailablebody": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6c697374756e617661696c61626c65626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.listunavailabletitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6c697374756e617661696c61626c657469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.offlinebody": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e6f66666c696e65626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.pickerempty": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e7069636b6572656d707479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.replaceconfirmbody": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e7265706c616365636f6e6669726d626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.replaceconfirmtitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e7265706c616365636f6e6669726d7469746c65",
    formatIntent: "text",
    arguments: [
      { name: "selecteddevicelabel", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.desktop.shared.copy.replaceconfirmtitlefallback": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e7265706c616365636f6e6669726d7469746c6566616c6c6261636b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.replacedevice": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e7265706c616365646576696365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.replaceofferbody": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e7265706c6163656f66666572626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.replaceoffertitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e7265706c6163656f666665727469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.settingsjournalopen": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73657474696e67736a6f75726e616c6f70656e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.settingslogexportsave": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73657474696e67736c6f676578706f727473617665",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.settingslogexporttitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73657474696e67736c6f676578706f72747469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.settingstabattentiona11y": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73657474696e6773746162617474656e74696f6e61313179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.settingstabupdatesdonea11y": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73657474696e677374616275706461746573646f6e6561313179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.setupapplabel": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73657475706170706c6162656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.setupback": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73657475706261636b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.setupconnectedtoyourjournal": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e7365747570636f6e6e6563746564746f796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.setupcontinue": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e7365747570636f6e74696e7565",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.setupjournalcardheading": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73657475706a6f75726e616c6361726468656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.setupmicrophoneheadline": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73657475706d6963726f70686f6e65686561646c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.setupopenyourjournal": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73657475706f70656e796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.setupscreenframecaption": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e736574757073637265656e6672616d6563617074696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.setupwelcomebody2": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e736574757077656c636f6d65626f647932",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.setupwindowtitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e736574757077696e646f777469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.sourcesbrowserconnectednow": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e736f757263657362726f77736572636f6e6e65637465646e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.sourcesbrowserdiscard": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e736f757263657362726f7773657264697363617264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.sourcesbrowserdiscardcommit": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e736f757263657362726f7773657264697363617264636f6d6d6974",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.sourcesbrowserdiscardconfirm": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e736f757263657362726f7773657264697363617264636f6e6669726d",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.sourcesbrowserheld": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e736f757263657362726f7773657268656c64",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.sourcesbrowserpages": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e736f757263657362726f777365727061676573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.storageunavailablebody": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73746f72616765756e617661696c61626c65626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.storageunavailabletitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e73746f72616765756e617661696c61626c657469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.targetmissingbody": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e7461726765746d697373696e67626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.targetmissingtitle": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e7461726765746d697373696e677469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.technicaldetails": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e746563686e6963616c64657461696c73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.copy.text": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e74657874",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "value2", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.desktop.shared.copy.tryagain": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e636f70792e747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.settings.add": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657474696e67732e616464",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.settings.excludedapps": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657474696e67732e6578636c7564656461707073",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.settings.gethelp": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657474696e67732e67657468656c70",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.settings.help": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657474696e67732e68656c70",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.settings.reportaproblem": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657474696e67732e7265706f72746170726f626c656d",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.settings.textcontent": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657474696e67732e74657874636f6e74656e74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.settings.updates": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657474696e67732e75706461746573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.settings.windowtitles": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657474696e67732e77696e646f777469746c6573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.setup.cancel": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657475702e63616e63656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.setup.pair": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657475702e70616972",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.setup.startatlogin": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657475702e737461727461746c6f67696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.setup.wizardpausefailure": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657475702e77697a61726470617573656661696c757265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.setup.wizardpausefailure2": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e73657475702e77697a61726470617573656661696c75726532",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.automaticupdates": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e6175746f6d6174696375706461746573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.checkforupdatesautomatically": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e636865636b666f72757064617465736175746f6d61746963616c6c79",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.checknow": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e636865636b6e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.dismiss": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e6469736d697373",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.download": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e646f776e6c6f6164",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.downloadupdatesinthebackground": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e646f776e6c6f616475706461746573696e7468656261636b67726f756e64",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.everyday": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e6576657279646179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.everymonth": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e65766572796d6f6e7468",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.everyweek": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e65766572797765656b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.howoften": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e686f776f6674656e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.nevercheckedforupdates": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e6e65766572636865636b6564666f7275706461746573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.textcontent": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e74657874636f6e74656e74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.desktop.shared.updates.whatsnew": {
    resourceKey: "m77696e646f77732e6465736b746f702e7368617265642e757064617465732e77686174736e6577",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.exclusions.activity": {
    resourceKey: "m77696e646f77732e6578636c7573696f6e732e6163746976697479",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.exclusions.redactedcount": {
    resourceKey: "m77696e646f77732e6578636c7573696f6e732e7265646163746564636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.export.savingfromjournal": {
    resourceKey: "m77696e646f77732e6578706f72742e736176696e6766726f6d6a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.addfolder": {
    resourceKey: "m77696e646f77732e666f6c646572732e616464666f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.addfolderplus": {
    resourceKey: "m77696e646f77732e666f6c646572732e616464666f6c646572706c7573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.allfolders": {
    resourceKey: "m77696e646f77732e666f6c646572732e616c6c666f6c64657273",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.alreadyadded": {
    resourceKey: "m77696e646f77732e666f6c646572732e616c72656164796164646564",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.back": {
    resourceKey: "m77696e646f77732e666f6c646572732e6261636b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.backfillstatus": {
    resourceKey: "m77696e646f77732e666f6c646572732e6261636b66696c6c737461747573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.bringinmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e6272696e67696e6d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.bringinolder": {
    resourceKey: "m77696e646f77732e666f6c646572732e6272696e67696e6f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.bringinone": {
    resourceKey: "m77696e646f77732e666f6c646572732e6272696e67696e6f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cantreadmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e63616e74726561646d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.cantreadone": {
    resourceKey: "m77696e646f77732e666f6c646572732e63616e74726561646f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.checkingfolder": {
    resourceKey: "m77696e646f77732e666f6c646572732e636865636b696e67666f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.chooseatleastone": {
    resourceKey: "m77696e646f77732e666f6c646572732e63686f6f736561746c656173746f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.confirmaction": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e636f6e6669726d616374696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.confirmbody": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e636f6e6669726d626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.confirmsize": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e636f6e6669726d73697a65",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.cloud.confirmtitle": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e636f6e6669726d7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.downloadingmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e646f776e6c6f6164696e676d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.cloud.downloadingone": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e646f776e6c6f6164696e676f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.heading": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.offnote": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e6f66666e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.onnote": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e6f6e6e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.pausedbatterymany": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e706175736564626174746572796d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.cloud.pausedbatteryone": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e706175736564626174746572796f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.pausedmeteredmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e7061757365646d6574657265646d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.cloud.pausedmeteredone": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e7061757365646d6574657265646f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.pausedofflinemany": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e7061757365646f66666c696e656d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.cloud.pausedofflineone": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e7061757365646f66666c696e656f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.previewoffmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e707265766965776f66666d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.cloud.previewoffone": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e707265766965776f66666f6e65",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.cloud.previewonmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e707265766965776f6e6d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.cloud.previewonone": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e707265766965776f6e6f6e65",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.cloud.toggle": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e746f67676c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.cloud.waitingoffmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e77616974696e676f66666d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.cloud.waitingoffone": {
    resourceKey: "m77696e646f77732e666f6c646572732e636c6f75642e77616974696e676f66666f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.estdaysmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e657374646179736d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.estdaysone": {
    resourceKey: "m77696e646f77732e666f6c646572732e657374646179736f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.estgloss": {
    resourceKey: "m77696e646f77732e666f6c646572732e657374676c6f7373",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.estheading": {
    resourceKey: "m77696e646f77732e666f6c646572732e65737468656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.estoffline": {
    resourceKey: "m77696e646f77732e666f6c646572732e6573746f66666c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.estsegmentsmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e6573747365676d656e74736d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.estsegmentsone": {
    resourceKey: "m77696e646f77732e666f6c646572732e6573747365676d656e74736f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.estthoughtsmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e65737474686f75676874736d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.estthoughtsone": {
    resourceKey: "m77696e646f77732e666f6c646572732e65737474686f75676874736f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.estunpaired": {
    resourceKey: "m77696e646f77732e666f6c646572732e657374756e706169726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.estvalues": {
    resourceKey: "m77696e646f77732e666f6c646572732e65737476616c756573",
    formatIntent: "text",
    arguments: [
      { name: "segments", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "days", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "thoughts", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.facetheading": {
    resourceKey: "m77696e646f77732e666f6c646572732e666163657468656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.facethelpactive": {
    resourceKey: "m77696e646f77732e666f6c646572732e666163657468656c70616374697665",
    formatIntent: "text",
    arguments: [
      { name: "facet", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.facethelpnone": {
    resourceKey: "m77696e646f77732e666f6c646572732e666163657468656c706e6f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.facethelpsetup": {
    resourceKey: "m77696e646f77732e666f6c646572732e666163657468656c707365747570",
    formatIntent: "text",
    arguments: [
      { name: "facet", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.facetjournalupdate": {
    resourceKey: "m77696e646f77732e666f6c646572732e66616365746a6f75726e616c757064617465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.facetnone": {
    resourceKey: "m77696e646f77732e666f6c646572732e66616365746e6f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.facetoffline": {
    resourceKey: "m77696e646f77732e666f6c646572732e66616365746f66666c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.facetunpaired": {
    resourceKey: "m77696e646f77732e666f6c646572732e6661636574756e706169726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.fallbackmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e66616c6c6261636b6d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.fallbackone": {
    resourceKey: "m77696e646f77732e666f6c646572732e66616c6c6261636b6f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.finishsetup": {
    resourceKey: "m77696e646f77732e666f6c646572732e66696e6973687365747570",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.folderlabel": {
    resourceKey: "m77696e646f77732e666f6c646572732e666f6c6465726c6162656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.frombefore": {
    resourceKey: "m77696e646f77732e666f6c646572732e66726f6d6265666f7265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.intro": {
    resourceKey: "m77696e646f77732e666f6c646572732e696e74726f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.journalupdate": {
    resourceKey: "m77696e646f77732e666f6c646572732e6a6f75726e616c757064617465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.documents": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e646f63756d656e7473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.documents.desc": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e646f63756d656e74732e64657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.notes": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e6e6f746573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.notes.desc": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e6e6f7465732e64657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.other": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e6f74686572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.other.desc": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e6f746865722e64657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.photos": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e70686f746f73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.photos.desc": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e70686f746f732e64657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.screenshots": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e73637265656e73686f7473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.screenshots.desc": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e73637265656e73686f74732e64657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.transcripts": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e7472616e73637269707473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kind.transcripts.desc": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e642e7472616e736372697074732e64657363",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.kindsgoingforward": {
    resourceKey: "m77696e646f77732e666f6c646572732e6b696e6473676f696e67666f7277617264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.many": {
    resourceKey: "m77696e646f77732e666f6c646572732e6d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.missing": {
    resourceKey: "m77696e646f77732e666f6c646572732e6d697373696e67",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.needattentionmany": {
    resourceKey: "m77696e646f77732e666f6c646572732e6e656564617474656e74696f6e6d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.norepeat": {
    resourceKey: "m77696e646f77732e666f6c646572732e6e6f726570656174",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.nothinguntilconfirm": {
    resourceKey: "m77696e646f77732e666f6c646572732e6e6f7468696e67756e74696c636f6e6669726d",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.off": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f6666",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.oncount": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f6e636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.oneintro": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f6e65696e74726f",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.openfolder": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f70656e666f6c646572",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.otheroff": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f746865726f6666",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.otheron": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f746865726f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.overlapbody": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f7665726c6170626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.overlapchoose": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f7665726c617063686f6f7365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.overlapfact.folder": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f7665726c6170666163742e666f6c646572",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.overlapfact.obsidian": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f7665726c6170666163742e6f6273696469616e",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.overlapfact.screenshots": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f7665726c6170666163742e73637265656e73686f7473",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.overlapheading.folder": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f7665726c617068656164696e672e666f6c646572",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.overlapheading.obsidian": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f7665726c617068656164696e672e6f6273696469616e",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.overlapheading.screenshots": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f7665726c617068656164696e672e73637265656e73686f7473",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.overlapoverride": {
    resourceKey: "m77696e646f77732e666f6c646572732e6f7665726c61706f76657272696465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.pageprogresscount": {
    resourceKey: "m77696e646f77732e666f6c646572732e7061676570726f6772657373636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "done", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "total", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.pausedcomputer": {
    resourceKey: "m77696e646f77732e666f6c646572732e706175736564636f6d7075746572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.pausedcount": {
    resourceKey: "m77696e646f77732e666f6c646572732e706175736564636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.pausedfolder": {
    resourceKey: "m77696e646f77732e666f6c646572732e706175736564666f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.pauselabel": {
    resourceKey: "m77696e646f77732e666f6c646572732e70617573656c6162656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.chooseinjournal": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e63686f6f7365696e6a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.chooseolderinjournal": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e63686f6f73656f6c646572696e6a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.exportgeneric": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e6578706f727467656e65726963",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.exporttakeout": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e6578706f727474616b656f7574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.futureonlynote": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e6675747572656f6e6c796e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.heading": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.interpretation": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e696e746572707265746174696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.interpretationnote": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e696e746572707265746174696f6e6e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.keeporiginals": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e6b6565706f726967696e616c73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.keeporiginalsnote": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e6b6565706f726967696e616c736e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.mixed": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e6d69786564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.openjournal": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e6f70656e6a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.personal": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e706572736f6e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.scanolder": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e7363616e6f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.setupintro": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e7365747570696e74726f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.spanactivityonly": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e7370616e61637469766974796f6e6c79",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.status": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e737461747573",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "inJournal", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "selected", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.photos.statuschoose": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e73746174757363686f6f7365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.statusinjournal": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e737461747573696e6a6f75726e616c",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.photos.statusnewonlyolder": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e7374617475736e65776f6e6c796f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.statusnone": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e7374617475736e6f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.statusolderscanned": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e7374617475736f6c6465727363616e6e6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.statusoriginals": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e7374617475736f726967696e616c73",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.photos.statuspaused": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e737461747573706175736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.statusscanning": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e7374617475737363616e6e696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.statusscanpaused": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e7374617475737363616e706175736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.statusundated": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e737461747573756e6461746564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.photos.statuswaitingnew": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e73746174757377616974696e676e6577",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.unavailablecount": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e756e617661696c61626c65636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.photos.useselection": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e75736573656c656374696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.useselectionoff": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e75736573656c656374696f6e6f6666",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.useselectionon": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e75736573656c656374696f6e6f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.photos.waitingdevice": {
    resourceKey: "m77696e646f77732e666f6c646572732e70686f746f732e77616974696e67646576696365",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.pickertitle": {
    resourceKey: "m77696e646f77732e666f6c646572732e7069636b65727469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.preview": {
    resourceKey: "m77696e646f77732e666f6c646572732e70726576696577",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.previewboth": {
    resourceKey: "m77696e646f77732e666f6c646572732e70726576696577626f7468",
    formatIntent: "text",
    arguments: [
      { name: "content", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "meta", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.previewcontentone": {
    resourceKey: "m77696e646f77732e666f6c646572732e70726576696577636f6e74656e746f6e65",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.previewcontentonly": {
    resourceKey: "m77696e646f77732e666f6c646572732e70726576696577636f6e74656e746f6e6c79",
    formatIntent: "text",
    arguments: [
      { name: "content", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.previewcount": {
    resourceKey: "m77696e646f77732e666f6c646572732e70726576696577636f756e74",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.previewcountone": {
    resourceKey: "m77696e646f77732e666f6c646572732e70726576696577636f756e746f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.previewfailed": {
    resourceKey: "m77696e646f77732e666f6c646572732e707265766965776661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.previewfrom": {
    resourceKey: "m77696e646f77732e666f6c646572732e7072657669657766726f6d",
    formatIntent: "text",
    arguments: [
      { name: "date", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.previewmetaone": {
    resourceKey: "m77696e646f77732e666f6c646572732e707265766965776d6574616f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.previewmetaonly": {
    resourceKey: "m77696e646f77732e666f6c646572732e707265766965776d6574616f6e6c79",
    formatIntent: "text",
    arguments: [
      { name: "meta", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.previewspan": {
    resourceKey: "m77696e646f77732e666f6c646572732e707265766965777370616e",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "start", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "end", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.previewspanone": {
    resourceKey: "m77696e646f77732e666f6c646572732e707265766965777370616e6f6e65",
    formatIntent: "text",
    arguments: [
      { name: "start", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "end", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.previewzero": {
    resourceKey: "m77696e646f77732e666f6c646572732e707265766965777a65726f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.refused": {
    resourceKey: "m77696e646f77732e666f6c646572732e72656675736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.remove": {
    resourceKey: "m77696e646f77732e666f6c646572732e72656d6f7665",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.removebody": {
    resourceKey: "m77696e646f77732e666f6c646572732e72656d6f7665626f6479",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.removeheading": {
    resourceKey: "m77696e646f77732e666f6c646572732e72656d6f766568656164696e67",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.resumelabel": {
    resourceKey: "m77696e646f77732e666f6c646572732e726573756d656c6162656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.scopenote": {
    resourceKey: "m77696e646f77732e666f6c646572732e73636f70656e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.software.confirmaction": {
    resourceKey: "m77696e646f77732e666f6c646572732e736f6674776172652e636f6e6669726d616374696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.software.confirmbody": {
    resourceKey: "m77696e646f77732e666f6c646572732e736f6674776172652e636f6e6669726d626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.software.confirmtitle": {
    resourceKey: "m77696e646f77732e666f6c646572732e736f6674776172652e636f6e6669726d7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.software.heading": {
    resourceKey: "m77696e646f77732e666f6c646572732e736f6674776172652e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.software.leftout": {
    resourceKey: "m77696e646f77732e666f6c646572732e736f6674776172652e6c6566746f7574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.software.offnote": {
    resourceKey: "m77696e646f77732e666f6c646572732e736f6674776172652e6f66666e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.software.onnote": {
    resourceKey: "m77696e646f77732e666f6c646572732e736f6674776172652e6f6e6e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.software.showall": {
    resourceKey: "m77696e646f77732e666f6c646572732e736f6674776172652e73686f77616c6c",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.software.staysnote": {
    resourceKey: "m77696e646f77732e666f6c646572732e736f6674776172652e73746179736e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.software.toggle": {
    resourceKey: "m77696e646f77732e666f6c646572732e736f6674776172652e746f67676c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.spanall": {
    resourceKey: "m77696e646f77732e666f6c646572732e7370616e616c6c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.spannothing": {
    resourceKey: "m77696e646f77732e666f6c646572732e7370616e6e6f7468696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.spansixmonths": {
    resourceKey: "m77696e646f77732e666f6c646572732e7370616e7369786d6f6e746873",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.spanthirty": {
    resourceKey: "m77696e646f77732e666f6c646572732e7370616e746869727479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.spanyear": {
    resourceKey: "m77696e646f77732e666f6c646572732e7370616e79656172",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.startfromtoday": {
    resourceKey: "m77696e646f77732e666f6c646572732e737461727466726f6d746f646179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.stays": {
    resourceKey: "m77696e646f77732e666f6c646572732e7374617973",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.tileprogresscount": {
    resourceKey: "m77696e646f77732e666f6c646572732e74696c6570726f6772657373636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "done", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "total", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.tiletitle": {
    resourceKey: "m77696e646f77732e666f6c646572732e74696c657469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.two": {
    resourceKey: "m77696e646f77732e666f6c646572732e74776f",
    formatIntent: "text",
    arguments: [
      { name: "first", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "second", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.unpaired": {
    resourceKey: "m77696e646f77732e666f6c646572732e756e706169726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.folders.unreadable": {
    resourceKey: "m77696e646f77732e666f6c646572732e756e7265616461626c65",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.waitingcount": {
    resourceKey: "m77696e646f77732e666f6c646572732e77616974696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.folders.whatcomesin": {
    resourceKey: "m77696e646f77732e666f6c646572732e77686174636f6d6573696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.close.a11y": {
    resourceKey: "m77696e646f77732e676c6f772e636c6f73652e61313179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.editor.placeholder.a11y": {
    resourceKey: "m77696e646f77732e676c6f772e656469746f722e706c616365686f6c6465722e61313179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.desktop.body": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e6465736b746f702e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.desktop.body.micdenied": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e6465736b746f702e626f64792e6d696364656e696564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.desktop.cta": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e6465736b746f702e637461",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.desktop.title": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e6465736b746f702e7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.footer.desktop": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e666f6f7465722e6465736b746f70",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.footer.shortcuts.desktop": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e666f6f7465722e73686f7274637574732e6465736b746f70",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.motion.pause.a11y": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e6d6f74696f6e2e70617573652e61313179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.motion.play.a11y": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e6d6f74696f6e2e706c61792e61313179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.tile.finish.caption.winlinux": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e74696c652e66696e6973682e63617074696f6e2e77696e6c696e7578",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.tile.finish.title": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e74696c652e66696e6973682e7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.tile.open.caption.windows": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e74696c652e6f70656e2e63617074696f6e2e77696e646f7773",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.tile.open.title": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e74696c652e6f70656e2e7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.tile.type.caption.desktop": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e74696c652e747970652e63617074696f6e2e6465736b746f70",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.tile.type.title": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e74696c652e747970652e7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.tile.voice.caption.winlinux": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e74696c652e766f6963652e63617074696f6e2e77696e6c696e7578",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.guide.tile.voice.title": {
    resourceKey: "m77696e646f77732e676c6f772e67756964652e74696c652e766f6963652e7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.menu.item": {
    resourceKey: "m77696e646f77732e676c6f772e6d656e752e6974656d",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.mode.type.a11y": {
    resourceKey: "m77696e646f77732e676c6f772e6d6f64652e747970652e61313179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.mode.voice.a11y": {
    resourceKey: "m77696e646f77732e676c6f772e6d6f64652e766f6963652e61313179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.name": {
    resourceKey: "m77696e646f77732e676c6f772e6e616d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.guide.button": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e67756964652e627574746f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.inputs.heading": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e696e707574732e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.mic.default": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e6d69632e64656661756c74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.mic.denied": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e6d69632e64656e696564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.mic.label": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e6d69632e6c6162656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.mic.listfailed": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e6d69632e6c6973746661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.mic.none": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e6d69632e6e6f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.mic.selectedmissing": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e6d69632e73656c65637465646d697373696e67",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.glow.settings.openossettings": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e6f70656e6f7373657474696e6773",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.savefailed": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e736176656661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.scene.garden": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e7363656e652e67617264656e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.scene.heading": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e7363656e652e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.scene.stars": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e7363656e652e7374617273",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.sensitivity.heading": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e73656e73697469766974792e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.sensitivity.help": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e73656e73697469766974792e68656c70",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.sensitivity.reset": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e73656e73697469766974792e7265736574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.shortcut.heading": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e73686f72746375742e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.shortcut.help": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e73686f72746375742e68656c70",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.settings.title": {
    resourceKey: "m77696e646f77732e676c6f772e73657474696e67732e7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.state.micdenied.desktop": {
    resourceKey: "m77696e646f77732e676c6f772e73746174652e6d696364656e6965642e6465736b746f70",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.state.miclost": {
    resourceKey: "m77696e646f77732e676c6f772e73746174652e6d69636c6f7374",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.state.micmissing": {
    resourceKey: "m77696e646f77732e676c6f772e73746174652e6d69636d697373696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.state.micselectedmissing": {
    resourceKey: "m77696e646f77732e676c6f772e73746174652e6d696373656c65637465646d697373696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.state.micunavailable": {
    resourceKey: "m77696e646f77732e676c6f772e73746174652e6d6963756e617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.state.notready": {
    resourceKey: "m77696e646f77732e676c6f772e73746174652e6e6f747265616479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.state.notready.retry": {
    resourceKey: "m77696e646f77732e676c6f772e73746174652e6e6f7472656164792e7265747279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.state.openfailed": {
    resourceKey: "m77696e646f77732e676c6f772e73746174652e6f70656e6661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.state.savefailed.generic": {
    resourceKey: "m77696e646f77732e676c6f772e73746174652e736176656661696c65642e67656e65726963",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.state.savefailed.storagefull": {
    resourceKey: "m77696e646f77732e676c6f772e73746174652e736176656661696c65642e73746f7261676566756c6c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.glow.state.sendconflict": {
    resourceKey: "m77696e646f77732e676c6f772e73746174652e73656e64636f6e666c696374",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.addmoresub": {
    resourceKey: "m77696e646f77732e686f6d652e6164646d6f7265737562",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.allpausedcount": {
    resourceKey: "m77696e646f77732e686f6d652e616c6c706175736564636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.home.allrunningcount": {
    resourceKey: "m77696e646f77732e686f6d652e616c6c72756e6e696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.home.discoverynotnow": {
    resourceKey: "m77696e646f77732e686f6d652e646973636f766572796e6f746e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.discoveryobsidianheading": {
    resourceKey: "m77696e646f77732e686f6d652e646973636f766572796f6273696469616e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.discoveryobsidianmany": {
    resourceKey: "m77696e646f77732e686f6d652e646973636f766572796f6273696469616e6d616e79",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.home.discoveryobsidianone": {
    resourceKey: "m77696e646f77732e686f6d652e646973636f766572796f6273696469616e6f6e65",
    formatIntent: "text",
    arguments: [
      { name: "vault", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.home.discoveryturnon": {
    resourceKey: "m77696e646f77732e686f6d652e646973636f766572797475726e6f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.pausedcount": {
    resourceKey: "m77696e646f77732e686f6d652e706175736564636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.home.runningcount": {
    resourceKey: "m77696e646f77732e686f6d652e72756e6e696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.home.runningpausedpair": {
    resourceKey: "m77696e646f77732e686f6d652e72756e6e696e6770617573656470616972",
    formatIntent: "text",
    arguments: [
      { name: "running", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "paused", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.home.tile.a11y.hint": {
    resourceKey: "m77696e646f77732e686f6d652e74696c652e613131792e68696e74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.tile.a11y.kind": {
    resourceKey: "m77696e646f77732e686f6d652e74696c652e613131792e6b696e64",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.tile.a11y.moved": {
    resourceKey: "m77696e646f77732e686f6d652e74696c652e613131792e6d6f766564",
    formatIntent: "text",
    arguments: [
      { name: "position", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.home.tile.menu.earlier": {
    resourceKey: "m77696e646f77732e686f6d652e74696c652e6d656e752e6561726c696572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.tile.menu.later": {
    resourceKey: "m77696e646f77732e686f6d652e74696c652e6d656e752e6c61746572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.tile.menu.unpin": {
    resourceKey: "m77696e646f77732e686f6d652e74696c652e6d656e752e756e70696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.tile.offline": {
    resourceKey: "m77696e646f77732e686f6d652e74696c652e6f66666c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.tile.origin.agent": {
    resourceKey: "m77696e646f77732e686f6d652e74696c652e6f726967696e2e6167656e74",
    formatIntent: "text",
    arguments: [
      { name: "agent", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.home.tile.origin.file": {
    resourceKey: "m77696e646f77732e686f6d652e74696c652e6f726967696e2e66696c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.home.tile.origin.record": {
    resourceKey: "m77696e646f77732e686f6d652e74696c652e6f726967696e2e7265636f7264",
    formatIntent: "text",
    arguments: [
      { name: "handle", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.home.tile.origin.record.nohandle": {
    resourceKey: "m77696e646f77732e686f6d652e74696c652e6f726967696e2e7265636f72642e6e6f68616e646c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.allhistory": {
    resourceKey: "m77696e646f77732e696d706f72742e616c6c686973746f7279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.cancelaction": {
    resourceKey: "m77696e646f77732e696d706f72742e63616e63656c616374696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.cancelactiona11y": {
    resourceKey: "m77696e646f77732e696d706f72742e63616e63656c616374696f6e61313179",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.a11ydismiss": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e613131796469736d697373",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.a11yimport": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e61313179696d706f7274",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.a11yimportblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e61313179696d706f7274626c6f67676572",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.a11yimportkeep": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e61313179696d706f72746b656570",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.a11yimportkeepblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e61313179696d706f72746b656570626c6f67676572",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.a11yrecover": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e613131797265636f766572",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.a11yreveal": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6131317972657665616c",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.actioncancel": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e63616e63656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actioncheckagain": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e636865636b616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actioncheckanother": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e636865636b616e6f74686572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actioncheckdefault": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e636865636b64656661756c74",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.actionchecknow": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e636865636b6e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionchooseanother": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e63686f6f7365616e6f74686572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionchoosefolder": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e63686f6f7365666f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionchooselocal": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e63686f6f73656c6f63616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionclose": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e636c6f7365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actiondismiss": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e6469736d697373",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionimport": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e696d706f7274",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionimportblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e696d706f7274626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionimportkeep": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e696d706f72746b656570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionimportkeepblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e696d706f72746b656570626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionreveal": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e72657665616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionshowagain": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e73686f77616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionswitchrepeat": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e737769746368726570656174",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.actiontryagain": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.actionturnoff": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616374696f6e7475726e6f6666",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.alldismissed": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e616c6c6469736d6973736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.cancelled": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e63616e63656c6c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.checkedheader": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636865636b6564686561646572",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "when", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.checkingdetail": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636865636b696e6764657461696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.checkingfolder": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636865636b696e67666f6c646572",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.confirmbtnentire": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d62746e656e74697265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmbtnfile": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d62746e66696c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmbtnleave": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d62746e6c65617665",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmbtnsendentire": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d62746e73656e64656e74697265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmdestination": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d64657374696e6174696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmhealthsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d6865616c746873697a6564",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.confirmhealthunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d6865616c7468756e73697a6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmmixedbloggersized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d6d69786564626c6f6767657273697a6564",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.confirmmixedbloggerunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d6d69786564626c6f67676572756e73697a6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmmixedgeminisized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d6d6978656467656d696e6973697a6564",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.confirmmixedgeminiunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d6d6978656467656d696e69756e73697a6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmmixedkeepbloggersized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d6d697865646b656570626c6f6767657273697a6564",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.confirmmixedkeepbloggerunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d6d697865646b656570626c6f67676572756e73697a6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmmixedkeepsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d6d697865646b65657073697a6564",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.confirmmixedkeepunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d6d697865646b656570756e73697a6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmregularautoremovesized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d726567756c61726175746f72656d6f766573697a6564",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.confirmregularautoremoveunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d726567756c61726175746f72656d6f7665756e73697a6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmregularkeepablesized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d726567756c61726b65657061626c6573697a6564",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.confirmregularkeepableunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d726567756c61726b65657061626c65756e73697a6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmwithphotosbloggersized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d7769746870686f746f73626c6f6767657273697a6564",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.confirmwithphotosbloggerunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d7769746870686f746f73626c6f67676572756e73697a6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmwithphotoskeepbloggersized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d7769746870686f746f736b656570626c6f6767657273697a6564",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.confirmwithphotoskeepbloggerunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d7769746870686f746f736b656570626c6f67676572756e73697a6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.confirmwithphotoskeepsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d7769746870686f746f736b65657073697a6564",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.confirmwithphotoskeepunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e636f6e6669726d7769746870686f746f736b656570756e73697a6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.defermark": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e64656665726d61726b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.deferoffline": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e64656665726f66666c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.deferunpaired": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6465666572756e706169726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.deferunsupported": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6465666572756e737570706f72746564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.detailsb1": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e64657461696c736231",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.detailsb2": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e64657461696c736232",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.detailsb3": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e64657461696c736233",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.detailsb4": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e64657461696c736234",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.detailstoggle": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e64657461696c73746f67676c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.dismissedtoggle": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6469736d6973736564746f67676c65",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.emptyclean": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e656d707479636c65616e",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.emptypartial": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e656d7074797061727469616c",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.heading": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.issueaccess": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6973737565616363657373",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.issuechanged": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e69737375656368616e676564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.issuefailed": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e69737375656661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.issuegone": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6973737565676f6e65",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.issueunavailable": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6973737565756e617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.kindblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6b696e64626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.kindchat": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6b696e6463686174",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.kindenex": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6b696e64656e6578",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.kindgemini": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6b696e6467656d696e69",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.kindhealth": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6b696e646865616c7468",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.kindjournal": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6b696e646a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.kindkeep": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6b696e646b656570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.kindkeepblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6b696e646b656570626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.metasized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6d65746173697a6564",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "date", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.metaunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6d657461756e73697a6564",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "date", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.mixedcaveatgemini": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6d6978656463617665617467656d696e69",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.mixedcaveatphotosdualblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6d6978656463617665617470686f746f736475616c626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.mixedcaveatphotosdualkeep": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6d6978656463617665617470686f746f736475616c6b656570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.mixedcaveatphotosdualkeepblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6d6978656463617665617470686f746f736475616c6b656570626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.mixedcaveatphotosnotesblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6d6978656463617665617470686f746f736e6f746573626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.mixedcaveatphotosnoteskeep": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6d6978656463617665617470686f746f736e6f7465736b656570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.mixedcaveatphotosnoteskeepblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6d6978656463617665617470686f746f736e6f7465736b656570626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.mixedcaveattakeout": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6d6978656463617665617474616b656f7574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.onetimeaccess": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6f6e6574696d65616363657373",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.onetimecloudbody": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6f6e6574696d65636c6f7564626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.onetimecloudheadline": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6f6e6574696d65636c6f7564686561646c696e65",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.otherheader": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6f74686572686561646572",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.othersubnote": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6f746865727375626e6f7465",
    formatIntent: "text",
    arguments: [
      { name: "repeatfolder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.overlaponetime": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6f7665726c61706f6e6574696d65",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.overlaprepeat": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6f7665726c6170726570656174",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.oversizechip": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6f76657273697a6563686970",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.oversizedetailsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6f76657273697a6564657461696c73697a6564",
    formatIntent: "text",
    arguments: [
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "limit", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.oversizedetailunsized": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e6f76657273697a6564657461696c756e73697a6564",
    formatIntent: "text",
    arguments: [
      { name: "limit", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.pausedaccessbody": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e706175736564616363657373626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.pausedaccessheadline": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e706175736564616363657373686561646c696e65",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.pausedcloudbody": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e706175736564636c6f7564626f6479",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.pausedcloudheadline": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e706175736564636c6f7564686561646c696e65",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.reasonblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonchat": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e63686174",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonenex": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e656e6578",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasongemini": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e67656d696e69",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonhealth": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e6865616c7468",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonjournalfolder": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e6a6f75726e616c666f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonjournalzip": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e6a6f75726e616c7a6970",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonkeep": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e6b656570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonkeepblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e6b656570626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonmixedblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e6d69786564626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonmixedgemini": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e6d6978656467656d696e69",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonmixedkeep": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e6d697865646b656570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonmixedkeepblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e6d697865646b656570626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonphotosblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e70686f746f73626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonphotoskeep": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e70686f746f736b656570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.reasonphotoskeepblogger": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e726561736f6e70686f746f736b656570626c6f67676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.repeatactiveidle": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e72657065617461637469766569646c65",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.repeatmeta": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e7265706561746d657461",
    formatIntent: "text",
    arguments: [
      { name: "when", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.repeatmetapartial": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e7265706561746d6574617061727469616c",
    formatIntent: "text",
    arguments: [
      { name: "when", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.repeatoptinempty": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e7265706561746f7074696e656d707479",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.repeatoptinenable": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e7265706561746f7074696e656e61626c65",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.repeatoptinheading": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e7265706561746f7074696e68656164696e67",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.repeatoptinmatches": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e7265706561746f7074696e6d617463686573",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.repeatoptinnotnow": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e7265706561746f7074696e6e6f746e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.scopedefault": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e73636f706564656661756c74",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.scopemanual": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e73636f70656d616e75616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.skippedbody": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e736b6970706564626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.skippedcounted": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e736b6970706564636f756e746564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.skippedlimit": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e736b69707065646c696d6974",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.skippedtoggle": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e736b6970706564746f67676c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.splitgap": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e73706c6974676170",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "missing", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.splitguidance": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e73706c697467756964616e6365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.splitheading": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e73706c697468656164696e67",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.splitunknown": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e73706c6974756e6b6e6f776e",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "parts", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.stopped": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e73746f70706564",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.switchbody": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e737769746368626f6479",
    formatIntent: "text",
    arguments: [
      { name: "oldfolder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.switchconfirm": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e737769746368636f6e6669726d",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.discovery.switchheading": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e73776974636868656164696e67",
    formatIntent: "text",
    arguments: [
      { name: "newfolder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.switchkeep": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e7377697463686b656570",
    formatIntent: "text",
    arguments: [
      { name: "oldfolder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.discovery.xdghome": {
    resourceKey: "m77696e646f77732e696d706f72742e646973636f766572792e786467686f6d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.errorchecksum": {
    resourceKey: "m77696e646f77732e696d706f72742e6572726f72636865636b73756d",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.errorexpired": {
    resourceKey: "m77696e646f77732e696d706f72742e6572726f7265787069726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.errornospace": {
    resourceKey: "m77696e646f77732e696d706f72742e6572726f726e6f7370616365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.errorunreadable": {
    resourceKey: "m77696e646f77732e696d706f72742e6572726f72756e7265616461626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.expiredword": {
    resourceKey: "m77696e646f77732e696d706f72742e65787069726564776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.holdoffline": {
    resourceKey: "m77696e646f77732e696d706f72742e686f6c646f66666c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.intro": {
    resourceKey: "m77696e646f77732e696d706f72742e696e74726f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.morehelper": {
    resourceKey: "m77696e646f77732e696d706f72742e6d6f726568656c706572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.readytoreviewword": {
    resourceKey: "m77696e646f77732e696d706f72742e7265616479746f726576696577776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.recenta11y": {
    resourceKey: "m77696e646f77732e696d706f72742e726563656e7461313179",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.recentarrivedplaina11y": {
    resourceKey: "m77696e646f77732e696d706f72742e726563656e7461727269766564706c61696e61313179",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.recentcomplete": {
    resourceKey: "m77696e646f77732e696d706f72742e726563656e74636f6d706c657465",
    formatIntent: "text",
    arguments: [
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.recentcompletea11y": {
    resourceKey: "m77696e646f77732e696d706f72742e726563656e74636f6d706c65746561313179",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.recentcompleteplaina11y": {
    resourceKey: "m77696e646f77732e696d706f72742e726563656e74636f6d706c657465706c61696e61313179",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.recentfailed": {
    resourceKey: "m77696e646f77732e696d706f72742e726563656e746661696c6564",
    formatIntent: "text",
    arguments: [
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.recentfaileda11y": {
    resourceKey: "m77696e646f77732e696d706f72742e726563656e746661696c656461313179",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.recentfailedplaina11y": {
    resourceKey: "m77696e646f77732e696d706f72742e726563656e746661696c6564706c61696e61313179",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.recentmeta": {
    resourceKey: "m77696e646f77732e696d706f72742e726563656e746d657461",
    formatIntent: "text",
    arguments: [
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.removereadybody": {
    resourceKey: "m77696e646f77732e696d706f72742e72656d6f76657265616479626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.reviewaction": {
    resourceKey: "m77696e646f77732e696d706f72742e726576696577616374696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.reviewactiona11y": {
    resourceKey: "m77696e646f77732e696d706f72742e726576696577616374696f6e61313179",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.reviewdetail": {
    resourceKey: "m77696e646f77732e696d706f72742e72657669657764657461696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.reviewdetailbody": {
    resourceKey: "m77696e646f77732e696d706f72742e72657669657764657461696c626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.reviewexpired": {
    resourceKey: "m77696e646f77732e696d706f72742e72657669657765787069726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.rowchecking": {
    resourceKey: "m77696e646f77732e696d706f72742e726f77636865636b696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.rowpaused": {
    resourceKey: "m77696e646f77732e696d706f72742e726f77706175736564",
    formatIntent: "text",
    arguments: [
      { name: "sent", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "total", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.rowprogress": {
    resourceKey: "m77696e646f77732e696d706f72742e726f7770726f6772657373",
    formatIntent: "text",
    arguments: [
      { name: "sent", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "total", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "percent", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.rowsending": {
    resourceKey: "m77696e646f77732e696d706f72742e726f7773656e64696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.sectionreview": {
    resourceKey: "m77696e646f77732e696d706f72742e73656374696f6e726576696577",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.sendagainaction": {
    resourceKey: "m77696e646f77732e696d706f72742e73656e64616761696e616374696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.sendagainactiona11y": {
    resourceKey: "m77696e646f77732e696d706f72742e73656e64616761696e616374696f6e61313179",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.stageddays": {
    resourceKey: "m77696e646f77732e696d706f72742e73746167656464617973",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.stagedfile": {
    resourceKey: "m77696e646f77732e696d706f72742e73746167656466696c65",
    formatIntent: "text",
    arguments: [
      { name: "file", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.stagedthoughts": {
    resourceKey: "m77696e646f77732e696d706f72742e73746167656474686f7567687473",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.stagedthoughtsdays": {
    resourceKey: "m77696e646f77732e696d706f72742e73746167656474686f756768747364617973",
    formatIntent: "cardinal",
    selectorVar: "thoughts",
    inlineSelectors: ["days"],
    arguments: [
      { name: "thoughts", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "thoughtsDisplay", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "days", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "daysDisplay", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.statusattentionheadline": {
    resourceKey: "m77696e646f77732e696d706f72742e737461747573617474656e74696f6e686561646c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.statusattentionsub": {
    resourceKey: "m77696e646f77732e696d706f72742e737461747573617474656e74696f6e737562",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.statusreviewheadline": {
    resourceKey: "m77696e646f77732e696d706f72742e737461747573726576696577686561646c696e65",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.statusreviewsub": {
    resourceKey: "m77696e646f77732e696d706f72742e737461747573726576696577737562",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.tilea11y": {
    resourceKey: "m77696e646f77732e696d706f72742e74696c6561313179",
    formatIntent: "text",
    arguments: [
      { name: "state", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "sub", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.tilechecking": {
    resourceKey: "m77696e646f77732e696d706f72742e74696c65636865636b696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.tilediscovery": {
    resourceKey: "m77696e646f77732e696d706f72742e74696c65646973636f76657279",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.tilediscoverya11y": {
    resourceKey: "m77696e646f77732e696d706f72742e74696c65646973636f7665727961313179",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.tilereadycount": {
    resourceKey: "m77696e646f77732e696d706f72742e74696c657265616479636f756e74",
    formatIntent: "text",
    arguments: [
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.tilesendingbytes": {
    resourceKey: "m77696e646f77732e696d706f72742e74696c6573656e64696e676279746573",
    formatIntent: "text",
    arguments: [
      { name: "sent", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "total", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.tilesendingcount": {
    resourceKey: "m77696e646f77732e696d706f72742e74696c6573656e64696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.tilesendingqueued": {
    resourceKey: "m77696e646f77732e696d706f72742e74696c6573656e64696e67717565756564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "sent", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "total", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.import.tilewaitingjournal": {
    resourceKey: "m77696e646f77732e696d706f72742e74696c6577616974696e676a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.import.waitingcount": {
    resourceKey: "m77696e646f77732e696d706f72742e77616974696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.local.confirm": {
    resourceKey: "m77696e646f77732e6c6f63616c2e636f6e6669726d",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.connectsubmit": {
    resourceKey: "m77696e646f77732e6c6f63616c2e636f6e6e6563747375626d6974",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.create": {
    resourceKey: "m77696e646f77732e6c6f63616c2e637265617465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.demodevices": {
    resourceKey: "m77696e646f77732e6c6f63616c2e64656d6f64657669636573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.demonetwork": {
    resourceKey: "m77696e646f77732e6c6f63616c2e64656d6f6e6574776f726b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.demopair": {
    resourceKey: "m77696e646f77732e6c6f63616c2e64656d6f70616972",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.demowhere": {
    resourceKey: "m77696e646f77732e6c6f63616c2e64656d6f7768657265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.dependency": {
    resourceKey: "m77696e646f77732e6c6f63616c2e646570656e64656e6379",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.doorcreate": {
    resourceKey: "m77696e646f77732e6c6f63616c2e646f6f72637265617465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.doorhaveone": {
    resourceKey: "m77696e646f77732e6c6f63616c2e646f6f72686176656f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.doorhaveonesub": {
    resourceKey: "m77696e646f77732e6c6f63616c2e646f6f72686176656f6e65737562",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.existing": {
    resourceKey: "m77696e646f77732e6c6f63616c2e6578697374696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.failed": {
    resourceKey: "m77696e646f77732e6c6f63616c2e6661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.help": {
    resourceKey: "m77696e646f77732e6c6f63616c2e68656c70",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.history": {
    resourceKey: "m77696e646f77732e6c6f63616c2e686973746f7279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.home": {
    resourceKey: "m77696e646f77732e6c6f63616c2e686f6d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.homeconnected": {
    resourceKey: "m77696e646f77732e6c6f63616c2e686f6d65636f6e6e6563746564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.homefilling": {
    resourceKey: "m77696e646f77732e6c6f63616c2e686f6d6566696c6c696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.homeinvite": {
    resourceKey: "m77696e646f77732e6c6f63616c2e686f6d65696e76697465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.homeleft": {
    resourceKey: "m77696e646f77732e6c6f63616c2e686f6d656c656674",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.local.homewaiting": {
    resourceKey: "m77696e646f77732e6c6f63616c2e686f6d6577616974696e67",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.local.homewaitingline": {
    resourceKey: "m77696e646f77732e6c6f63616c2e686f6d6577616974696e676c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.incomplete": {
    resourceKey: "m77696e646f77732e6c6f63616c2e696e636f6d706c657465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.intro": {
    resourceKey: "m77696e646f77732e6c6f63616c2e696e74726f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.legendbook": {
    resourceKey: "m77696e646f77732e6c6f63616c2e6c6567656e64626f6f6b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.legenddevice": {
    resourceKey: "m77696e646f77732e6c6f63616c2e6c6567656e64646576696365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.legendplay": {
    resourceKey: "m77696e646f77732e6c6f63616c2e6c6567656e64706c6179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.link": {
    resourceKey: "m77696e646f77732e6c6f63616c2e6c696e6b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.pairinglink": {
    resourceKey: "m77696e646f77732e6c6f63616c2e70616972696e676c696e6b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.pasteplaceholder": {
    resourceKey: "m77696e646f77732e6c6f63616c2e7061737465706c616365686f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.save": {
    resourceKey: "m77696e646f77732e6c6f63616c2e73617665",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.saveretrying": {
    resourceKey: "m77696e646f77732e6c6f63616c2e736176657265747279696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.start": {
    resourceKey: "m77696e646f77732e6c6f63616c2e7374617274",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.wait": {
    resourceKey: "m77696e646f77732e6c6f63616c2e77616974",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.local.waiting": {
    resourceKey: "m77696e646f77732e6c6f63616c2e77616974696e67",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.local.welcome": {
    resourceKey: "m77696e646f77732e6c6f63616c2e77656c636f6d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.logs.availablelogsareshownbelowcheckthe": {
    resourceKey: "m77696e646f77732e6c6f67732e617661696c61626c656c6f677361726573686f776e62656c6f77636865636b746865",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.logs.copysaved": {
    resourceKey: "m77696e646f77732e6c6f67732e636f70797361766564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.logs.couldntreadthelogfilestry": {
    resourceKey: "m77696e646f77732e6c6f67732e636f756c646e74726561647468656c6f6766696c6573747279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.logs.nologfilesareavailableyettry": {
    resourceKey: "m77696e646f77732e6c6f67732e6e6f6c6f6766696c6573617265617661696c61626c65796574747279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.logs.norecentlogsareavailableyettry": {
    resourceKey: "m77696e646f77732e6c6f67732e6e6f726563656e746c6f6773617265617661696c61626c65796574747279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.logs.readthelogsbelowthenchoosewhether": {
    resourceKey: "m77696e646f77732e6c6f67732e726561647468656c6f677362656c6f777468656e63686f6f736577686574686572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.logs.textcontent": {
    resourceKey: "m77696e646f77732e6c6f67732e74657874636f6e74656e74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.logs.textcontent2": {
    resourceKey: "m77696e646f77732e6c6f67732e74657874636f6e74656e7432",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.logs.textcontent3": {
    resourceKey: "m77696e646f77732e6c6f67732e74657874636f6e74656e7433",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.logs.textcontent4": {
    resourceKey: "m77696e646f77732e6c6f67732e74657874636f6e74656e7434",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.logs.textcontent5": {
    resourceKey: "m77696e646f77732e6c6f67732e74657874636f6e74656e7435",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notice.everythingsavedonthispcisgoing": {
    resourceKey: "m77696e646f77732e6e6f746963652e65766572797468696e6773617665646f6e7468697370636973676f696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notice.everythingyouturnedonisgoinginto": {
    resourceKey: "m77696e646f77732e6e6f746963652e65766572797468696e67796f757475726e65646f6e6973676f696e67696e746f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notice.intakeisrunningagain": {
    resourceKey: "m77696e646f77732e6e6f746963652e696e74616b65697372756e6e696e67616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notice.intakeranintoaproblem": {
    resourceKey: "m77696e646f77732e6e6f746963652e696e74616b6572616e696e746f6170726f626c656d",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notice.itsgoingintoyourjournalagain": {
    resourceKey: "m77696e646f77732e6e6f746963652e697473676f696e67696e746f796f75726a6f75726e616c616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notice.solstoneisstilloneverythingissaved": {
    resourceKey: "m77696e646f77732e6e6f746963652e736f6c73746f6e6569737374696c6c6f6e65766572797468696e6769737361766564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notice.theisback": {
    resourceKey: "m77696e646f77732e6e6f746963652e74686569736261636b",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.notice.theneedsyourpermission": {
    resourceKey: "m77696e646f77732e6e6f746963652e7468656e65656473796f75727065726d697373696f6e",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.notice.thesolstoneiconinthetaskbarsays": {
    resourceKey: "m77696e646f77732e6e6f746963652e746865736f6c73746f6e6569636f6e696e7468657461736b62617273617973",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notice.windowsprivacysettingsareblockingitturn": {
    resourceKey: "m77696e646f77732e6e6f746963652e77696e646f77737072697661637973657474696e6773617265626c6f636b696e6769747475726e",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.notice.yourjournalisbackinreach": {
    resourceKey: "m77696e646f77732e6e6f746963652e796f75726a6f75726e616c69736261636b696e7265616368",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notice.yourjournalisoutofreach": {
    resourceKey: "m77696e646f77732e6e6f746963652e796f75726a6f75726e616c69736f75746f667265616368",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.apionly": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6170696f6e6c79",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.body": {
    resourceKey: "m77696e646f77732e6e6f74696365732e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.denied": {
    resourceKey: "m77696e646f77732e6e6f74696365732e64656e696564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.deniedcta": {
    resourceKey: "m77696e646f77732e6e6f74696365732e64656e696564637461",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.device.offline.body": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6465766963652e6f66666c696e652e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.device.offline.recovered": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6465766963652e6f66666c696e652e7265636f7665726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.device.offline.title": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6465766963652e6f66666c696e652e7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.device.permission.body": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6465766963652e7065726d697373696f6e2e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.device.permission.recovered": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6465766963652e7065726d697373696f6e2e7265636f7665726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.device.permission.title": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6465766963652e7065726d697373696f6e2e7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.device.resolved": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6465766963652e7265736f6c766564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.device.stopped.body": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6465766963652e73746f707065642e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.device.stopped.recovered": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6465766963652e73746f707065642e7265636f7665726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.device.stopped.title": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6465766963652e73746f707065642e7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.history": {
    resourceKey: "m77696e646f77732e6e6f74696365732e686973746f7279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.locked": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6c6f636b6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.off": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6f6666",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.offline": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6f66666c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.older": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.on": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.open": {
    resourceKey: "m77696e646f77732e6e6f74696365732e6f70656e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.recovery": {
    resourceKey: "m77696e646f77732e6e6f74696365732e7265636f76657279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.section": {
    resourceKey: "m77696e646f77732e6e6f74696365732e73656374696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.toggle": {
    resourceKey: "m77696e646f77732e6e6f74696365732e746f67676c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.notices.unpaired": {
    resourceKey: "m77696e646f77732e6e6f74696365732e756e706169726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.obsidian.chooseobsidianvault": {
    resourceKey: "m77696e646f77732e6f6273696469616e2e63686f6f73656f6273696469616e7661756c74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.obsidian.vault": {
    resourceKey: "m77696e646f77732e6f6273696469616e2e7661756c74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.obsidian.warning": {
    resourceKey: "m77696e646f77732e6f6273696469616e2e7761726e696e67",
    formatIntent: "text",
    arguments: [
      { name: "vault", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.obsidian.warningdate": {
    resourceKey: "m77696e646f77732e6f6273696469616e2e7761726e696e6764617465",
    formatIntent: "text",
    arguments: [
      { name: "vault", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "date", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.obsidian.warningdevice": {
    resourceKey: "m77696e646f77732e6f6273696469616e2e7761726e696e67646576696365",
    formatIntent: "text",
    arguments: [
      { name: "vault", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "device", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.obsidian.warningdevicedate": {
    resourceKey: "m77696e646f77732e6f6273696469616e2e7761726e696e6764657669636564617465",
    formatIntent: "text",
    arguments: [
      { name: "vault", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "device", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "date", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.pair.abandon": {
    resourceKey: "m77696e646f77732e706169722e6162616e646f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.abandonbody": {
    resourceKey: "m77696e646f77732e706169722e6162616e646f6e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.alreadypaired": {
    resourceKey: "m77696e646f77732e706169722e616c7265616479706169726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.checking": {
    resourceKey: "m77696e646f77732e706169722e636865636b696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.compare": {
    resourceKey: "m77696e646f77732e706169722e636f6d70617265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.details": {
    resourceKey: "m77696e646f77732e706169722e64657461696c73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.disconnect": {
    resourceKey: "m77696e646f77732e706169722e646973636f6e6e656374",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.disconnectbody": {
    resourceKey: "m77696e646f77732e706169722e646973636f6e6e656374626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.disconnectconfirm": {
    resourceKey: "m77696e646f77732e706169722e646973636f6e6e656374636f6e6669726d",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.disconnectfailed": {
    resourceKey: "m77696e646f77732e706169722e646973636f6e6e6563746661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.disconnectfirst": {
    resourceKey: "m77696e646f77732e706169722e646973636f6e6e6563746669727374",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.ended": {
    resourceKey: "m77696e646f77732e706169722e656e646564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.endedbody": {
    resourceKey: "m77696e646f77732e706169722e656e646564626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.full": {
    resourceKey: "m77696e646f77732e706169722e66756c6c",
    formatIntent: "text",
    arguments: [
      { name: "color1", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "picture1", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "angle1", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "color2", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "picture2", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "angle2", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "word1", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "word2", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.pair.insecure": {
    resourceKey: "m77696e646f77732e706169722e696e736563757265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.interrupted": {
    resourceKey: "m77696e646f77732e706169722e696e746572727570746564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.invalid": {
    resourceKey: "m77696e646f77732e706169722e696e76616c6964",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.keep": {
    resourceKey: "m77696e646f77732e706169722e6b656570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.keeppaired": {
    resourceKey: "m77696e646f77732e706169722e6b656570706169726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.link": {
    resourceKey: "m77696e646f77732e706169722e6c696e6b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.local": {
    resourceKey: "m77696e646f77732e706169722e6c6f63616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.localcheck": {
    resourceKey: "m77696e646f77732e706169722e6c6f63616c636865636b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.localfail": {
    resourceKey: "m77696e646f77732e706169722e6c6f63616c6661696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.localmismatch": {
    resourceKey: "m77696e646f77732e706169722e6c6f63616c6d69736d61746368",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.mismatch": {
    resourceKey: "m77696e646f77732e706169722e6d69736d61746368",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.pending": {
    resourceKey: "m77696e646f77732e706169722e70656e64696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.restart": {
    resourceKey: "m77696e646f77732e706169722e72657374617274",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.retained": {
    resourceKey: "m77696e646f77732e706169722e72657461696e6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.storagebody": {
    resourceKey: "m77696e646f77732e706169722e73746f72616765626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.unfinished": {
    resourceKey: "m77696e646f77732e706169722e756e66696e6973686564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.unknown": {
    resourceKey: "m77696e646f77732e706169722e756e6b6e6f776e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pair.unreadable": {
    resourceKey: "m77696e646f77732e706169722e756e7265616461626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pill.held": {
    resourceKey: "m77696e646f77732e70696c6c2e68656c64",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pill.heldwaitingcount": {
    resourceKey: "m77696e646f77732e70696c6c2e68656c6477616974696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.pill.offline": {
    resourceKey: "m77696e646f77732e70696c6c2e6f66666c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pill.offlinewaitingcount": {
    resourceKey: "m77696e646f77732e70696c6c2e6f66666c696e6577616974696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.pill.readytoreviewcount": {
    resourceKey: "m77696e646f77732e70696c6c2e7265616479746f726576696577636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.pill.refused": {
    resourceKey: "m77696e646f77732e70696c6c2e72656675736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pill.refusedwaitingcount": {
    resourceKey: "m77696e646f77732e70696c6c2e7265667573656477616974696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.pill.syncingcount": {
    resourceKey: "m77696e646f77732e70696c6c2e73796e63696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.pill.syncinglinger": {
    resourceKey: "m77696e646f77732e70696c6c2e73796e63696e676c696e676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pill.syncpaused": {
    resourceKey: "m77696e646f77732e70696c6c2e73796e63706175736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.pill.syncpausedwaitingcount": {
    resourceKey: "m77696e646f77732e70696c6c2e73796e6370617573656477616974696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.pill.waitingcount": {
    resourceKey: "m77696e646f77732e70696c6c2e77616974696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.quantity.hours": {
    resourceKey: "m77696e646f77732e7175616e746974792e686f757273",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.quantity.items": {
    resourceKey: "m77696e646f77732e7175616e746974792e6974656d73",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.quantity.minutes": {
    resourceKey: "m77696e646f77732e7175616e746974792e6d696e75746573",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.quantity.notes": {
    resourceKey: "m77696e646f77732e7175616e746974792e6e6f746573",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.quantity.pages": {
    resourceKey: "m77696e646f77732e7175616e746974792e7061676573",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.quantity.screenshots": {
    resourceKey: "m77696e646f77732e7175616e746974792e73637265656e73686f7473",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.reopen.again": {
    resourceKey: "m77696e646f77732e72656f70656e2e616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.reopen.check": {
    resourceKey: "m77696e646f77732e72656f70656e2e636865636b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.reopen.closed": {
    resourceKey: "m77696e646f77732e72656f70656e2e636c6f736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.reopen.hide": {
    resourceKey: "m77696e646f77732e72656f70656e2e68696465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.reopen.page": {
    resourceKey: "m77696e646f77732e72656f70656e2e70616765",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.reopen.preview": {
    resourceKey: "m77696e646f77732e72656f70656e2e70726576696577",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.reopen.timeout": {
    resourceKey: "m77696e646f77732e72656f70656e2e74696d656f7574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.reopen.unverified": {
    resourceKey: "m77696e646f77732e72656f70656e2e756e7665726966696564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.screen.activitydegradeddetail": {
    resourceKey: "m77696e646f77732e73637265656e2e6163746976697479646567726164656464657461696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.screen.activityfaultdetail": {
    resourceKey: "m77696e646f77732e73637265656e2e61637469766974796661756c7464657461696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.screen.activityfaulttile": {
    resourceKey: "m77696e646f77732e73637265656e2e61637469766974796661756c7474696c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.screen.faultdetail": {
    resourceKey: "m77696e646f77732e73637265656e2e6661756c7464657461696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.screen.faulttile": {
    resourceKey: "m77696e646f77732e73637265656e2e6661756c7474696c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.screen.policyfaultdetail": {
    resourceKey: "m77696e646f77732e73637265656e2e706f6c6963796661756c7464657461696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.screen.policyfaulttile": {
    resourceKey: "m77696e646f77732e73637265656e2e706f6c6963796661756c7474696c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.screen.resetexclusions": {
    resourceKey: "m77696e646f77732e73637265656e2e72657365746578636c7573696f6e73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.screen.resetexclusionsfailed": {
    resourceKey: "m77696e646f77732e73637265656e2e72657365746578636c7573696f6e736661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.screen.turnoffactivity": {
    resourceKey: "m77696e646f77732e73637265656e2e7475726e6f66666163746976697479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.screenshots.bringcount": {
    resourceKey: "m77696e646f77732e73637265656e73686f74732e6272696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.screenshots.cantcount": {
    resourceKey: "m77696e646f77732e73637265656e73686f74732e63616e74636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.screenshots.unreadable": {
    resourceKey: "m77696e646f77732e73637265656e73686f74732e756e7265616461626c65",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.screenshots.unreadablecount": {
    resourceKey: "m77696e646f77732e73637265656e73686f74732e756e7265616461626c65636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.share.close": {
    resourceKey: "m77696e646f77732e73686172652e636c6f7365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.share.image": {
    resourceKey: "m77696e646f77732e73686172652e696d616765",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.share.many": {
    resourceKey: "m77696e646f77732e73686172652e6d616e79",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.share.one": {
    resourceKey: "m77696e646f77732e73686172652e6f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.share.text": {
    resourceKey: "m77696e646f77732e73686172652e74657874",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.share.uncertain": {
    resourceKey: "m77696e646f77732e73686172652e756e6365727461696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.share.unsupported": {
    resourceKey: "m77696e646f77732e73686172652e756e737570706f72746564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.sharedsources.also": {
    resourceKey: "m77696e646f77732e736861726564736f75726365732e616c736f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.sharedsources.labelage": {
    resourceKey: "m77696e646f77732e736861726564736f75726365732e6c6162656c616765",
    formatIntent: "text",
    arguments: [
      { name: "label", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.sharedsources.labelstate": {
    resourceKey: "m77696e646f77732e736861726564736f75726365732e6c6162656c7374617465",
    formatIntent: "text",
    arguments: [
      { name: "label", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "state", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.sharedsources.labelstateage": {
    resourceKey: "m77696e646f77732e736861726564736f75726365732e6c6162656c7374617465616765",
    formatIntent: "text",
    arguments: [
      { name: "label", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "state", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.sharedsources.many": {
    resourceKey: "m77696e646f77732e736861726564736f75726365732e6d616e79",
    formatIntent: "text",
    arguments: [
      { name: "count", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.sharedsources.one": {
    resourceKey: "m77696e646f77732e736861726564736f75726365732e6f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.sharedsources.stateage": {
    resourceKey: "m77696e646f77732e736861726564736f75726365732e7374617465616765",
    formatIntent: "text",
    arguments: [
      { name: "state", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "relative", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.socialjoin.checking": {
    resourceKey: "m77696e646f77732e736f6369616c6a6f696e2e636865636b696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.socialjoin.discardinvite": {
    resourceKey: "m77696e646f77732e736f6369616c6a6f696e2e64697363617264696e76697465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.socialjoin.needsupdatebody": {
    resourceKey: "m77696e646f77732e736f6369616c6a6f696e2e6e65656473757064617465626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.socialjoin.needsupdatetitle": {
    resourceKey: "m77696e646f77732e736f6369616c6a6f696e2e6e656564737570646174657469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.socialjoin.notreadybody": {
    resourceKey: "m77696e646f77732e736f6369616c6a6f696e2e6e6f747265616479626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.socialjoin.notreadytitle": {
    resourceKey: "m77696e646f77732e736f6369616c6a6f696e2e6e6f7472656164797469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.socialjoin.openyourjournal": {
    resourceKey: "m77696e646f77732e736f6369616c6a6f696e2e6f70656e796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.socialjoin.stillneedsupdate": {
    resourceKey: "m77696e646f77732e736f6369616c6a6f696e2e7374696c6c6e65656473757064617465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.socialjoin.stillnotready": {
    resourceKey: "m77696e646f77732e736f6369616c6a6f696e2e7374696c6c6e6f747265616479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.socialjoin.unreachable": {
    resourceKey: "m77696e646f77732e736f6369616c6a6f696e2e756e726561636861626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.technical.listfailed": {
    resourceKey: "m77696e646f77732e746563686e6963616c2e6c6973746661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.technical.onthisdevice": {
    resourceKey: "m77696e646f77732e746563686e6963616c2e6f6e74686973646576696365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.technical.quarantinenote": {
    resourceKey: "m77696e646f77732e746563686e6963616c2e71756172616e74696e656e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.technical.refusedcount": {
    resourceKey: "m77696e646f77732e746563686e6963616c2e72656675736564636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.technical.remove": {
    resourceKey: "m77696e646f77732e746563686e6963616c2e72656d6f7665",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.technical.removeconfirm": {
    resourceKey: "m77696e646f77732e746563686e6963616c2e72656d6f7665636f6e6669726d",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.technical.removefailed": {
    resourceKey: "m77696e646f77732e746563686e6963616c2e72656d6f76656661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tile.menu.manage": {
    resourceKey: "m77696e646f77732e74696c652e6d656e752e6d616e616765",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tile.menu.moreoptions": {
    resourceKey: "m77696e646f77732e74696c652e6d656e752e6d6f72656f7074696f6e73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tile.menu.reload": {
    resourceKey: "m77696e646f77732e74696c652e6d656e752e72656c6f6164",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tile.menu.reloadtile": {
    resourceKey: "m77696e646f77732e74696c652e6d656e752e72656c6f616474696c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tile.notice.busy": {
    resourceKey: "m77696e646f77732e74696c652e6e6f746963652e62757379",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tile.notice.caption": {
    resourceKey: "m77696e646f77732e74696c652e6e6f746963652e63617074696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tile.notice.closed": {
    resourceKey: "m77696e646f77732e74696c652e6e6f746963652e636c6f736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tile.notice.gate": {
    resourceKey: "m77696e646f77732e74696c652e6e6f746963652e67617465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tile.notice.offline": {
    resourceKey: "m77696e646f77732e74696c652e6e6f746963652e6f66666c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tile.notice.unpaired": {
    resourceKey: "m77696e646f77732e74696c652e6e6f746963652e756e706169726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tile.window.title": {
    resourceKey: "m77696e646f77732e74696c652e77696e646f772e7469746c65",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "origin", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.time.checkedday": {
    resourceKey: "m77696e646f77732e74696d652e636865636b6564646179",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.time.checkedhour": {
    resourceKey: "m77696e646f77732e74696d652e636865636b6564686f7572",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.time.checkedminute": {
    resourceKey: "m77696e646f77732e74696d652e636865636b65646d696e757465",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.time.nextsave": {
    resourceKey: "m77696e646f77732e74696d652e6e65787473617665",
    formatIntent: "text",
    arguments: [
      { name: "minutes", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "seconds", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.time.takenhours": {
    resourceKey: "m77696e646f77732e74696d652e74616b656e686f757273",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.tray.checkforupdates": {
    resourceKey: "m77696e646f77732e747261792e636865636b666f7275706461746573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.connectedallcaughtup": {
    resourceKey: "m77696e646f77732e747261792e636f6e6e6563746564616c6c6361756768747570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.connectedwaitingcount": {
    resourceKey: "m77696e646f77732e747261792e636f6e6e656374656477616974696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.tray.lessthanaminute": {
    resourceKey: "m77696e646f77732e747261792e6c6573737468616e616d696e757465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.needsarestart": {
    resourceKey: "m77696e646f77732e747261792e6e656564736172657374617274",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.onbut": {
    resourceKey: "m77696e646f77732e747261792e6f6e627574",
    formatIntent: "text",
    arguments: [
      { name: "needs", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.tray.onconnectedtoyourjournal": {
    resourceKey: "m77696e646f77732e747261792e6f6e636f6e6e6563746564746f796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.onnotconnectedtoajournal": {
    resourceKey: "m77696e646f77732e747261792e6f6e6e6f74636f6e6e6563746564746f616a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.onsavedonthispc": {
    resourceKey: "m77696e646f77732e747261792e6f6e73617665646f6e746869737063",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.solstonewaitingforyoutoconfirmyour": {
    resourceKey: "m77696e646f77732e747261792e736f6c73746f6e6577616974696e67666f72796f75746f636f6e6669726d796f7572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.starting": {
    resourceKey: "m77696e646f77732e747261792e7374617274696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.storagefaultforowner": {
    resourceKey: "m77696e646f77732e747261792e73746f726167656661756c74666f726f776e6572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.text": {
    resourceKey: "m77696e646f77732e747261792e74657874",
    formatIntent: "text",
    arguments: [
      { name: "tooltip", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "notice", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.tray.theneedspermissioninwindowssettings": {
    resourceKey: "m77696e646f77732e747261792e7468656e656564737065726d697373696f6e696e77696e646f777373657474696e6773",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.tray.thestoppedgoingintoyourjournal": {
    resourceKey: "m77696e646f77732e747261792e74686573746f70706564676f696e67696e746f796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.tray.unknownjournalseenat": {
    resourceKey: "m77696e646f77732e747261792e756e6b6e6f776e6a6f75726e616c7365656e6174",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.tray.unknownjournalseenthroughtherelay": {
    resourceKey: "m77696e646f77732e747261792e756e6b6e6f776e6a6f75726e616c7365656e7468726f75676874686572656c6179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.updateavailable": {
    resourceKey: "m77696e646f77732e747261792e757064617465617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.updatecheckfailed": {
    resourceKey: "m77696e646f77732e747261792e757064617465636865636b6661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.tray.updateready": {
    resourceKey: "m77696e646f77732e747261792e7570646174657265616479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.accesswasdenied": {
    resourceKey: "m77696e646f77732e75692e61636365737377617364656e696564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.accesswasdeniedcheckwindowspermissionsfor": {
    resourceKey: "m77696e646f77732e75692e61636365737377617364656e696564636865636b77696e646f77737065726d697373696f6e73666f72",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.activex474d1b75": {
    resourceKey: "m77696e646f77732e75692e616374697665783437346431623735",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.activex68f50a9b": {
    resourceKey: "m77696e646f77732e75692e616374697665783638663530613962",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.activex96879611": {
    resourceKey: "m77696e646f77732e75692e616374697665783936383739363131",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.activity": {
    resourceKey: "m77696e646f77732e75692e6163746976697479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.activityisstillon": {
    resourceKey: "m77696e646f77732e75692e616374697669747969737374696c6c6f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.addappnameswindowtitlesandpage": {
    resourceKey: "m77696e646f77732e75692e6164646170706e616d657377696e646f777469746c6573616e6470616765",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.addmore": {
    resourceKey: "m77696e646f77732e75692e6164646d6f7265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.addspdfsaudioimagesandtextyouchoosehereordropont": {
    resourceKey: "m77696e646f77732e75692e6164647370646673617564696f696d61676573616e6474657874796f7563686f6f7365686572656f7264726f706f6e74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.addthesolstoneextension": {
    resourceKey: "m77696e646f77732e75692e616464746865736f6c73746f6e65657874656e73696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.addto": {
    resourceKey: "m77696e646f77732e75692e616464746f",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.aglobalshortcuttopauseandresume": {
    resourceKey: "m77696e646f77732e75692e61676c6f62616c73686f7274637574746f7061757365616e64726573756d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.allcaughtup": {
    resourceKey: "m77696e646f77732e75692e616c6c6361756768747570",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.allofit": {
    resourceKey: "m77696e646f77732e75692e616c6c6f666974",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.allsourceson": {
    resourceKey: "m77696e646f77732e75692e616c6c736f75726365736f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.alouderinputforquietmicrophoneschanges": {
    resourceKey: "m77696e646f77732e75692e616c6f75646572696e707574666f7271756965746d6963726f70686f6e65736368616e676573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.alreadyonhome": {
    resourceKey: "m77696e646f77732e75692e616c72656164796f6e686f6d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.amountsince": {
    resourceKey: "m77696e646f77732e75692e616d6f756e7473696e6365",
    formatIntent: "text",
    arguments: [
      { name: "total", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "date", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.anewlinkfromyourjournalcanbepastedhere": {
    resourceKey: "m77696e646f77732e75692e616e65776c696e6b66726f6d796f75726a6f75726e616c63616e626570617374656468657265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.anotherpairinglinkcouldnotbeadded": {
    resourceKey: "m77696e646f77732e75692e616e6f7468657270616972696e676c696e6b636f756c646e6f7462656164646564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.april": {
    resourceKey: "m77696e646f77732e75692e617072696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.arg0": {
    resourceKey: "m77696e646f77732e75692e61726730",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0arg1": {
    resourceKey: "m77696e646f77732e75692e6172673061726731",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arg1", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0arg1arg2": {
    resourceKey: "m77696e646f77732e75692e617267306172673161726732",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arg1", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arg2", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0bytes": {
    resourceKey: "m77696e646f77732e75692e617267306279746573",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0gb": {
    resourceKey: "m77696e646f77732e75692e617267306762",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0kb": {
    resourceKey: "m77696e646f77732e75692e617267306b62",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0kbx75b11ba1": {
    resourceKey: "m77696e646f77732e75692e617267306b62783735623131626131",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0mb": {
    resourceKey: "m77696e646f77732e75692e617267306d62",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0mbxff882f00": {
    resourceKey: "m77696e646f77732e75692e617267306d62786666383832663030",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0minago": {
    resourceKey: "m77696e646f77732e75692e617267306d696e61676f",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0needsattention": {
    resourceKey: "m77696e646f77732e75692e617267306e65656473617474656e74696f6e",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0ofarg1inyourjournal": {
    resourceKey: "m77696e646f77732e75692e617267306f6661726731696e796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arg1", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0tb": {
    resourceKey: "m77696e646f77732e75692e617267307462",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.arg0x211b8ba1": {
    resourceKey: "m77696e646f77732e75692e61726730783231316238626131",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.ascreenshotalreadyinyourjournalstaysthereifyoude": {
    resourceKey: "m77696e646f77732e75692e6173637265656e73686f74616c7265616479696e796f75726a6f75726e616c737461797374686572656966796f756465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.ascreenshotthatsonlycopiedtotheclipboardisntsave": {
    resourceKey: "m77696e646f77732e75692e6173637265656e73686f7474686174736f6e6c79636f70696564746f746865636c6970626f61726469736e7473617665",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.asegmentisa5minutelocal": {
    resourceKey: "m77696e646f77732e75692e617365676d656e74697361356d696e7574656c6f63616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.attentionneeded": {
    resourceKey: "m77696e646f77732e75692e617474656e74696f6e6e6565646564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.audio": {
    resourceKey: "m77696e646f77732e75692e617564696f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.august": {
    resourceKey: "m77696e646f77732e75692e617567757374",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.automaticchecksareoff": {
    resourceKey: "m77696e646f77732e75692e6175746f6d61746963636865636b736172656f6666",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.automaticchecksareon": {
    resourceKey: "m77696e646f77732e75692e6175746f6d61746963636865636b736172656f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.awindowthatclosesormovescan": {
    resourceKey: "m77696e646f77732e75692e6177696e646f7774686174636c6f7365736f726d6f76657363616e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.backgrounddatauserestricted": {
    resourceKey: "m77696e646f77732e75692e6261636b67726f756e646461746175736572657374726963746564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.browsers": {
    resourceKey: "m77696e646f77732e75692e62726f7773657273",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.browserstateunavailable": {
    resourceKey: "m77696e646f77732e75692e62726f777365727374617465756e617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.change": {
    resourceKey: "m77696e646f77732e75692e6368616e6765",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.checkedjustnow": {
    resourceKey: "m77696e646f77732e75692e636865636b65646a7573746e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.checkforupdates": {
    resourceKey: "m77696e646f77732e75692e636865636b666f7275706461746573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.checking": {
    resourceKey: "m77696e646f77732e75692e636865636b696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.checkingforupdates": {
    resourceKey: "m77696e646f77732e75692e636865636b696e67666f7275706461746573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.checkingword": {
    resourceKey: "m77696e646f77732e75692e636865636b696e67776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.checkingyourjournal": {
    resourceKey: "m77696e646f77732e75692e636865636b696e67796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.chooseafolder": {
    resourceKey: "m77696e646f77732e75692e63686f6f736561666f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.chooseafolderxdbec742d": {
    resourceKey: "m77696e646f77732e75692e63686f6f736561666f6c646572786462656337343264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.chooseanapptoexclude": {
    resourceKey: "m77696e646f77732e75692e63686f6f7365616e617070746f6578636c756465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.choosearunningapp": {
    resourceKey: "m77696e646f77732e75692e63686f6f73656172756e6e696e67617070",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.choosefiles": {
    resourceKey: "m77696e646f77732e75692e63686f6f736566696c6573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.choosefolder": {
    resourceKey: "m77696e646f77732e75692e63686f6f7365666f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.choosehowfarbacktostartthenbringthemin": {
    resourceKey: "m77696e646f77732e75692e63686f6f7365686f776661726261636b746f73746172747468656e6272696e677468656d696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.choosethefolderyourscreenshotssaveto": {
    resourceKey: "m77696e646f77732e75692e63686f6f7365746865666f6c646572796f757273637265656e73686f747373617665746f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.choosewhatstaysoutofyourjournal": {
    resourceKey: "m77696e646f77732e75692e63686f6f73657768617473746179736f75746f66796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.claimednotverified": {
    resourceKey: "m77696e646f77732e75692e636c61696d65646e6f747665726966696564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.clickthenpressyourshortcut": {
    resourceKey: "m77696e646f77732e75692e636c69636b7468656e7072657373796f757273686f7274637574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.closenavigation": {
    resourceKey: "m77696e646f77732e75692e636c6f73656e617669676174696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.computersound": {
    resourceKey: "m77696e646f77732e75692e636f6d7075746572736f756e64",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.computersoundlevel": {
    resourceKey: "m77696e646f77732e75692e636f6d7075746572736f756e646c6576656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.confirmthemark": {
    resourceKey: "m77696e646f77732e75692e636f6e6669726d7468656d61726b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.confirmyourjournalsmarktoopen": {
    resourceKey: "m77696e646f77732e75692e636f6e6669726d796f75726a6f75726e616c736d61726b746f6f70656e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.connectajournal": {
    resourceKey: "m77696e646f77732e75692e636f6e6e656374616a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.connected": {
    resourceKey: "m77696e646f77732e75692e636f6e6e6563746564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.connectedto": {
    resourceKey: "m77696e646f77732e75692e636f6e6e6563746564746f",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.connecting": {
    resourceKey: "m77696e646f77732e75692e636f6e6e656374696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.connectingx3d6df245": {
    resourceKey: "m77696e646f77732e75692e636f6e6e656374696e67783364366466323435",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.connection": {
    resourceKey: "m77696e646f77732e75692e636f6e6e656374696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.connecttoyourjournal": {
    resourceKey: "m77696e646f77732e75692e636f6e6e656374746f796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.connectyourjournal": {
    resourceKey: "m77696e646f77732e75692e636f6e6e656374796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.continuethisconnection": {
    resourceKey: "m77696e646f77732e75692e636f6e74696e756574686973636f6e6e656374696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.copied": {
    resourceKey: "m77696e646f77732e75692e636f70696564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.copythefulllinkfromyourchatandopenitagain": {
    resourceKey: "m77696e646f77732e75692e636f707974686566756c6c6c696e6b66726f6d796f757263686174616e646f70656e6974616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldnotpausetryagain": {
    resourceKey: "m77696e646f77732e75692e636f756c646e6f747061757365747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldnotresumetryagain": {
    resourceKey: "m77696e646f77732e75692e636f756c646e6f74726573756d65747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldnotsavethischoiceitmay": {
    resourceKey: "m77696e646f77732e75692e636f756c646e6f74736176657468697363686f69636569746d6179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldnotsavethisdismissaltryagain": {
    resourceKey: "m77696e646f77732e75692e636f756c646e6f7473617665746869736469736d697373616c747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldnotsaveturningthisoffitisoffnowbutmayturnon": {
    resourceKey: "m77696e646f77732e75692e636f756c646e6f74736176657475726e696e67746869736f6666697469736f66666e6f776275746d61797475726e6f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldnotsaveturningthisonitstaysofftryagain": {
    resourceKey: "m77696e646f77732e75692e636f756c646e6f74736176657475726e696e67746869736f6e697473746179736f6666747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldnotsaveyoursetupprogresstry": {
    resourceKey: "m77696e646f77732e75692e636f756c646e6f7473617665796f7572736574757070726f6772657373747279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldnotupdatestartatlogin": {
    resourceKey: "m77696e646f77732e75692e636f756c646e6f74757064617465737461727461746c6f67696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntcheckforupdates": {
    resourceKey: "m77696e646f77732e75692e636f756c646e74636865636b666f7275706461746573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntcheckforupdatessolstonewas": {
    resourceKey: "m77696e646f77732e75692e636f756c646e74636865636b666f7275706461746573736f6c73746f6e65776173",
    formatIntent: "text",
    arguments: [
      { name: "v", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.couldntcountyourscreenshots": {
    resourceKey: "m77696e646f77732e75692e636f756c646e74636f756e74796f757273637265656e73686f7473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntdownloadsolstone": {
    resourceKey: "m77696e646f77732e75692e636f756c646e74646f776e6c6f6164736f6c73746f6e65",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.couldntdownloadupdate": {
    resourceKey: "m77696e646f77732e75692e636f756c646e74646f776e6c6f6164757064617465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntfindascreenshotsfolderonthispcchoosethefo": {
    resourceKey: "m77696e646f77732e75692e636f756c646e7466696e646173637265656e73686f7473666f6c6465726f6e74686973706363686f6f7365746865666f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntfinishdiscardingwhatsleft": {
    resourceKey: "m77696e646f77732e75692e636f756c646e7466696e69736864697363617264696e6777686174736c656674",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntinstallupdate": {
    resourceKey: "m77696e646f77732e75692e636f756c646e74696e7374616c6c757064617465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntloadthesolstoneapps": {
    resourceKey: "m77696e646f77732e75692e636f756c646e746c6f6164746865736f6c73746f6e6561707073",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntopenthestorepagein": {
    resourceKey: "m77696e646f77732e75692e636f756c646e746f70656e74686573746f726570616765696e",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.couldntopenyourjournal": {
    resourceKey: "m77696e646f77732e75692e636f756c646e746f70656e796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntopenyourjournaltryagain": {
    resourceKey: "m77696e646f77732e75692e636f756c646e746f70656e796f75726a6f75726e616c747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntreachyourjournaloveryour": {
    resourceKey: "m77696e646f77732e75692e636f756c646e747265616368796f75726a6f75726e616c6f766572796f7572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntreadimportsonthisdevicenothinghasbeenremo": {
    resourceKey: "m77696e646f77732e75692e636f756c646e7472656164696d706f7274736f6e746869736465766963656e6f7468696e676861736265656e72656d6f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntreadyoursavedsourcechoices": {
    resourceKey: "m77696e646f77732e75692e636f756c646e7472656164796f75727361766564736f7572636563686f69636573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntregisterthatshortcut": {
    resourceKey: "m77696e646f77732e75692e636f756c646e7472656769737465727468617473686f7274637574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntremovethistryagain": {
    resourceKey: "m77696e646f77732e75692e636f756c646e7472656d6f766574686973747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntturntryagain": {
    resourceKey: "m77696e646f77732e75692e636f756c646e747475726e747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.couldntverifyjournalsonothing": {
    resourceKey: "m77696e646f77732e75692e636f756c646e747665726966796a6f75726e616c736f6e6f7468696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.dayago": {
    resourceKey: "m77696e646f77732e75692e64617961676f",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.december": {
    resourceKey: "m77696e646f77732e75692e646563656d626572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.deliveredcount": {
    resourceKey: "m77696e646f77732e75692e64656c697665726564636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.desktopactivity": {
    resourceKey: "m77696e646f77732e75692e6465736b746f706163746976697479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.devicechoice": {
    resourceKey: "m77696e646f77732e75692e64657669636563686f696365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.devicepriority": {
    resourceKey: "m77696e646f77732e75692e6465766963657072696f72697479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.disable": {
    resourceKey: "m77696e646f77732e75692e64697361626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.dontstartatlogin": {
    resourceKey: "m77696e646f77732e75692e646f6e74737461727461746c6f67696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.downloaddeferredconnectionstatusunknown": {
    resourceKey: "m77696e646f77732e75692e646f776e6c6f61646465666572726564636f6e6e656374696f6e737461747573756e6b6e6f776e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.downloaddeferredmeteredconnection": {
    resourceKey: "m77696e646f77732e75692e646f776e6c6f616464656665727265646d657465726564636f6e6e656374696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.downloaddeferredwhileroaming": {
    resourceKey: "m77696e646f77732e75692e646f776e6c6f616464656665727265647768696c65726f616d696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.downloadingsolstone": {
    resourceKey: "m77696e646f77732e75692e646f776e6c6f6164696e67736f6c73746f6e65",
    formatIntent: "text",
    arguments: [
      { name: "v", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.downloadthelatestfromsolstoneappdownloadwindows": {
    resourceKey: "m77696e646f77732e75692e646f776e6c6f61647468656c617465737466726f6d736f6c73746f6e65617070646f776e6c6f616477696e646f7773",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.edgeandfirefoxsettoenglish": {
    resourceKey: "m77696e646f77732e75692e65646765616e6466697265666f78736574746f656e676c697368",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.enable": {
    resourceKey: "m77696e646f77732e75692e656e61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.enablethepauseresumeshortcut": {
    resourceKey: "m77696e646f77732e75692e656e61626c657468657061757365726573756d6573686f7274637574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.errorword": {
    resourceKey: "m77696e646f77732e75692e6572726f72776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.esctocancel": {
    resourceKey: "m77696e646f77732e75692e657363746f63616e63656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.everypicturesavedinarg0comesinnotonlyyourscreens": {
    resourceKey: "m77696e646f77732e75692e6576657279706963747572657361766564696e61726730636f6d6573696e6e6f746f6e6c79796f757273637265656e73",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.everythingisinyourjournal": {
    resourceKey: "m77696e646f77732e75692e65766572797468696e676973696e796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.exclude": {
    resourceKey: "m77696e646f77732e75692e6578636c756465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.exclusionactivity": {
    resourceKey: "m77696e646f77732e75692e6578636c7573696f6e6163746976697479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.failedtoacquiresetuplock": {
    resourceKey: "m77696e646f77732e75692e6661696c6564746f6163717569726573657475706c6f636b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.february": {
    resourceKey: "m77696e646f77732e75692e6665627275617279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.file": {
    resourceKey: "m77696e646f77732e75692e66696c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.files": {
    resourceKey: "m77696e646f77732e75692e66696c6573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.finishconnecting": {
    resourceKey: "m77696e646f77732e75692e66696e697368636f6e6e656374696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.finishconnectingtoyourjournal": {
    resourceKey: "m77696e646f77732e75692e66696e697368636f6e6e656374696e67746f796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.finishthecurrentconnectionthentryagain": {
    resourceKey: "m77696e646f77732e75692e66696e69736874686563757272656e74636f6e6e656374696f6e7468656e747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.folder": {
    resourceKey: "m77696e646f77732e75692e666f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.foundjournalpc": {
    resourceKey: "m77696e646f77732e75692e666f756e646a6f75726e616c7063",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.from": {
    resourceKey: "m77696e646f77732e75692e66726f6d",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.frombeforetoday": {
    resourceKey: "m77696e646f77732e75692e66726f6d6265666f7265746f646179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.gettingready": {
    resourceKey: "m77696e646f77732e75692e67657474696e677265616479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.gettingreadyconnectingtoyourjournal": {
    resourceKey: "m77696e646f77732e75692e67657474696e677265616479636f6e6e656374696e67746f796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.gettingthisdeviceready": {
    resourceKey: "m77696e646f77732e75692e67657474696e67746869736465766963657265616479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.globalshortcut": {
    resourceKey: "m77696e646f77732e75692e676c6f62616c73686f7274637574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.goesalongwithit": {
    resourceKey: "m77696e646f77732e75692e676f6573616c6f6e67776974686974",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.goodafternoon": {
    resourceKey: "m77696e646f77732e75692e676f6f6461667465726e6f6f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.goodevening": {
    resourceKey: "m77696e646f77732e75692e676f6f646576656e696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.goodlateafternoon": {
    resourceKey: "m77696e646f77732e75692e676f6f646c61746561667465726e6f6f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.goodmorning": {
    resourceKey: "m77696e646f77732e75692e676f6f646d6f726e696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.holdoneormoreofctrlalt": {
    resourceKey: "m77696e646f77732e75692e686f6c646f6e656f726d6f72656f666374726c616c74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.home": {
    resourceKey: "m77696e646f77732e75692e686f6d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.homex4e7a5cec": {
    resourceKey: "m77696e646f77732e75692e686f6d65783465376135636563",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.hourago": {
    resourceKey: "m77696e646f77732e75692e686f757261676f",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.hourscount": {
    resourceKey: "m77696e646f77732e75692e686f757273636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.howoftentocheckforupdates": {
    resourceKey: "m77696e646f77732e75692e686f776f6674656e746f636865636b666f7275706461746573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.idle": {
    resourceKey: "m77696e646f77732e75692e69646c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.ifyouhaventyetaddthe": {
    resourceKey: "m77696e646f77732e75692e6966796f75686176656e74796574616464746865",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.import": {
    resourceKey: "m77696e646f77732e75692e696d706f7274",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.importswaitonthisdeviceuntilyouconnectajournal": {
    resourceKey: "m77696e646f77732e75692e696d706f727473776169746f6e74686973646576696365756e74696c796f75636f6e6e656374616a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.importswaituntilyouconfirmyourjournalsmark": {
    resourceKey: "m77696e646f77732e75692e696d706f72747377616974756e74696c796f75636f6e6669726d796f75726a6f75726e616c736d61726b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.importswaituntilyourjournalisupdated": {
    resourceKey: "m77696e646f77732e75692e696d706f72747377616974756e74696c796f75726a6f75726e616c697375706461746564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.inputgain": {
    resourceKey: "m77696e646f77732e75692e696e7075746761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.installing": {
    resourceKey: "m77696e646f77732e75692e696e7374616c6c696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.installingsolstone": {
    resourceKey: "m77696e646f77732e75692e696e7374616c6c696e67736f6c73746f6e65",
    formatIntent: "text",
    arguments: [
      { name: "v", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.inyourjournal": {
    resourceKey: "m77696e646f77732e75692e696e796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.inyourjournalchoosepairadeviceandpastethelinkher": {
    resourceKey: "m77696e646f77732e75692e696e796f75726a6f75726e616c63686f6f73657061697261646576696365616e6470617374657468656c696e6b686572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.itinstallsthenexttimethesolstoneappstartsincludi": {
    resourceKey: "m77696e646f77732e75692e6974696e7374616c6c737468656e65787474696d65746865736f6c73746f6e65617070737461727473696e636c756469",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.itslargerthanyourjournaltakes": {
    resourceKey: "m77696e646f77732e75692e6974736c61726765727468616e796f75726a6f75726e616c74616b6573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.january": {
    resourceKey: "m77696e646f77732e75692e6a616e75617279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.journaldetails": {
    resourceKey: "m77696e646f77732e75692e6a6f75726e616c64657461696c73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.journallastreached": {
    resourceKey: "m77696e646f77732e75692e6a6f75726e616c6c61737472656163686564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.journalneedsupdatebeforecantake": {
    resourceKey: "m77696e646f77732e75692e6a6f75726e616c6e656564737570646174656265666f726563616e74616b65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.journalsync": {
    resourceKey: "m77696e646f77732e75692e6a6f75726e616c73796e63",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.journalupdateneeded": {
    resourceKey: "m77696e646f77732e75692e6a6f75726e616c7570646174656e6565646564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.journalversion": {
    resourceKey: "m77696e646f77732e75692e6a6f75726e616c76657273696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.july": {
    resourceKey: "m77696e646f77732e75692e6a756c79",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.june": {
    resourceKey: "m77696e646f77732e75692e6a756e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.keeponwhilepausedorscreenis": {
    resourceKey: "m77696e646f77732e75692e6b6565706f6e7768696c657061757365646f7273637265656e6973",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.keepprivatewindowsoutofyourjournal": {
    resourceKey: "m77696e646f77732e75692e6b6565707072697661746577696e646f77736f75746f66796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.keptonthispc": {
    resourceKey: "m77696e646f77732e75692e6b6570746f6e746869737063",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.keptonthispcnotreachingyour": {
    resourceKey: "m77696e646f77732e75692e6b6570746f6e7468697370636e6f747265616368696e67796f7572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.key.alt": {
    resourceKey: "m77696e646f77732e75692e6b65792e616c74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.key.ctrl": {
    resourceKey: "m77696e646f77732e75692e6b65792e6374726c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.key.shift": {
    resourceKey: "m77696e646f77732e75692e6b65792e7368696674",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.key.space": {
    resourceKey: "m77696e646f77732e75692e6b65792e7370616365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.key.win": {
    resourceKey: "m77696e646f77732e75692e6b65792e77696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.label": {
    resourceKey: "m77696e646f77732e75692e6c6162656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.lastchecked": {
    resourceKey: "m77696e646f77732e75692e6c617374636865636b6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.lastreached": {
    resourceKey: "m77696e646f77732e75692e6c61737472656163686564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.lasttakenin": {
    resourceKey: "m77696e646f77732e75692e6c61737474616b656e696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.leftout": {
    resourceKey: "m77696e646f77732e75692e6c6566746f7574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.madebysolpbc": {
    resourceKey: "m77696e646f77732e75692e6d6164656279736f6c706263",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.march": {
    resourceKey: "m77696e646f77732e75692e6d61726368",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.mark": {
    resourceKey: "m77696e646f77732e75692e6d61726b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.markunavailable": {
    resourceKey: "m77696e646f77732e75692e6d61726b756e617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.markunavailablex5acbd11e": {
    resourceKey: "m77696e646f77732e75692e6d61726b756e617661696c61626c65783561636264313165",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.may": {
    resourceKey: "m77696e646f77732e75692e6d6179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.microphone": {
    resourceKey: "m77696e646f77732e75692e6d6963726f70686f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.microphonelevel": {
    resourceKey: "m77696e646f77732e75692e6d6963726f70686f6e656c6576656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.microphones": {
    resourceKey: "m77696e646f77732e75692e6d6963726f70686f6e6573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.minuteago": {
    resourceKey: "m77696e646f77732e75692e6d696e75746561676f",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.minutescount": {
    resourceKey: "m77696e646f77732e75692e6d696e75746573636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.moreaboutthis": {
    resourceKey: "m77696e646f77732e75692e6d6f726561626f757474686973",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.moreimports": {
    resourceKey: "m77696e646f77732e75692e6d6f7265696d706f727473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.movedown": {
    resourceKey: "m77696e646f77732e75692e6d6f7665646f776e",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.moveup": {
    resourceKey: "m77696e646f77732e75692e6d6f76657570",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.n1passwordbitwardenandtheotherpasswordmanager": {
    resourceKey: "m77696e646f77732e75692e6e3170617373776f726462697477617264656e616e647468656f7468657270617373776f72646d616e61676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.needsattentionword": {
    resourceKey: "m77696e646f77732e75692e6e65656473617474656e74696f6e776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.needspermission": {
    resourceKey: "m77696e646f77732e75692e6e656564737065726d697373696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.next": {
    resourceKey: "m77696e646f77732e75692e6e657874",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nextsave": {
    resourceKey: "m77696e646f77732e75692e6e65787473617665",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nobrowserconnectednow": {
    resourceKey: "m77696e646f77732e75692e6e6f62726f77736572636f6e6e65637465646e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nocredentialaccess": {
    resourceKey: "m77696e646f77732e75692e6e6f63726564656e7469616c616363657373",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.noexclusionsactive": {
    resourceKey: "m77696e646f77732e75692e6e6f6578636c7573696f6e73616374697665",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.noidentitypresented": {
    resourceKey: "m77696e646f77732e75692e6e6f6964656e7469747970726573656e746564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.noinputdevice": {
    resourceKey: "m77696e646f77732e75692e6e6f696e707574646576696365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nokeywordsyet": {
    resourceKey: "m77696e646f77732e75692e6e6f6b6579776f726473796574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nolocaljournaltoconnectto": {
    resourceKey: "m77696e646f77732e75692e6e6f6c6f63616c6a6f75726e616c746f636f6e6e656374746f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nomicrophonefound": {
    resourceKey: "m77696e646f77732e75692e6e6f6d6963726f70686f6e65666f756e64",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nomicrophoneinputdevices": {
    resourceKey: "m77696e646f77732e75692e6e6f6d6963726f70686f6e65696e70757464657669636573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nomicrophoneisavailableconnectorenableoneinwindo": {
    resourceKey: "m77696e646f77732e75692e6e6f6d6963726f70686f6e656973617661696c61626c65636f6e6e6563746f72656e61626c656f6e65696e77696e646f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nonedisplay": {
    resourceKey: "m77696e646f77732e75692e6e6f6e65646973706c6179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nootherappsrunning": {
    resourceKey: "m77696e646f77732e75692e6e6f6f746865726170707372756e6e696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.noroommorerightnownew": {
    resourceKey: "m77696e646f77732e75692e6e6f726f6f6d6d6f726572696768746e6f776e6577",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.noshortcutset": {
    resourceKey: "m77696e646f77732e75692e6e6f73686f7274637574736574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nosoundoutputfound": {
    resourceKey: "m77696e646f77732e75692e6e6f736f756e646f7574707574666f756e64",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nosoundoutputisavailableconnectorenableoneinwind": {
    resourceKey: "m77696e646f77732e75692e6e6f736f756e646f75747075746973617661696c61626c65636f6e6e6563746f72656e61626c656f6e65696e77696e64",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.notanswered": {
    resourceKey: "m77696e646f77732e75692e6e6f74616e737765726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.notavailable": {
    resourceKey: "m77696e646f77732e75692e6e6f74617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.notavailablerightnow": {
    resourceKey: "m77696e646f77732e75692e6e6f74617661696c61626c6572696768746e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.notcheckedforupdatesyet": {
    resourceKey: "m77696e646f77732e75692e6e6f74636865636b6564666f7275706461746573796574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.notesinjournal": {
    resourceKey: "m77696e646f77732e75692e6e6f746573696e6a6f75726e616c",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "sent", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "found", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.notgoingtoyourjournalrightnoweachonesayswhy": {
    resourceKey: "m77696e646f77732e75692e6e6f74676f696e67746f796f75726a6f75726e616c72696768746e6f77656163686f6e6573617973776879",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nothingexcludedyet": {
    resourceKey: "m77696e646f77732e75692e6e6f7468696e676578636c75646564796574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nothingfrombeforetoday": {
    resourceKey: "m77696e646f77732e75692e6e6f7468696e6766726f6d6265666f7265746f646179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nothingwaitingtosync": {
    resourceKey: "m77696e646f77732e75692e6e6f7468696e6777616974696e67746f73796e63",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nothingwassavedonthisdevice": {
    resourceKey: "m77696e646f77732e75692e6e6f7468696e6777617373617665646f6e74686973646576696365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nothingyet": {
    resourceKey: "m77696e646f77732e75692e6e6f7468696e67796574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nothingyetxec5a8da6": {
    resourceKey: "m77696e646f77732e75692e6e6f7468696e67796574786563356138646136",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.notonthiscomputer": {
    resourceKey: "m77696e646f77732e75692e6e6f746f6e74686973636f6d7075746572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.notpresented": {
    resourceKey: "m77696e646f77732e75692e6e6f7470726573656e746564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.notreachingyourjournalrightnow": {
    resourceKey: "m77696e646f77732e75692e6e6f747265616368696e67796f75726a6f75726e616c72696768746e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.notreported": {
    resourceKey: "m77696e646f77732e75692e6e6f747265706f72746564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.notyet": {
    resourceKey: "m77696e646f77732e75692e6e6f74796574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.nousagedataiseversentupdate": {
    resourceKey: "m77696e646f77732e75692e6e6f75736167656461746169736576657273656e74757064617465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.november": {
    resourceKey: "m77696e646f77732e75692e6e6f76656d626572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.october": {
    resourceKey: "m77696e646f77732e75692e6f63746f626572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.offline": {
    resourceKey: "m77696e646f77732e75692e6f66666c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.onlywhatthesolstoneappcantellisascreenshotcomesi": {
    resourceKey: "m77696e646f77732e75692e6f6e6c7977686174746865736f6c73746f6e6561707063616e74656c6c69736173637265656e73686f74636f6d657369",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.onthesitesyouallowthesolstoneextensiontakesinthe": {
    resourceKey: "m77696e646f77732e75692e6f6e7468657369746573796f75616c6c6f77746865736f6c73746f6e65657874656e73696f6e74616b6573696e746865",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.onthisdevice": {
    resourceKey: "m77696e646f77732e75692e6f6e74686973646576696365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.openfolder": {
    resourceKey: "m77696e646f77732e75692e6f70656e666f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.opennavigation": {
    resourceKey: "m77696e646f77732e75692e6f70656e6e617669676174696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.opensettings": {
    resourceKey: "m77696e646f77732e75692e6f70656e73657474696e6773",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.opensoundsettings": {
    resourceKey: "m77696e646f77732e75692e6f70656e736f756e6473657474696e6773",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.openwindowssettings": {
    resourceKey: "m77696e646f77732e75692e6f70656e77696e646f777373657474696e6773",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.otherfilesinarg0staywheretheyare": {
    resourceKey: "m77696e646f77732e75692e6f7468657266696c6573696e6172673073746179776865726574686579617265",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.pageaddresses": {
    resourceKey: "m77696e646f77732e75692e70616765616464726573736573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pageaddressesedgeandchrome": {
    resourceKey: "m77696e646f77732e75692e7061676561646472657373657365646765616e646368726f6d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pairagain": {
    resourceKey: "m77696e646f77732e75692e70616972616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pairedwith": {
    resourceKey: "m77696e646f77732e75692e70616972656477697468",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.pairing": {
    resourceKey: "m77696e646f77732e75692e70616972696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pairingcancellednothingthispchaskept": {
    resourceKey: "m77696e646f77732e75692e70616972696e6763616e63656c6c65646e6f7468696e677468697370636861736b657074",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pairingdidntgothroughgeta": {
    resourceKey: "m77696e646f77732e75692e70616972696e676469646e74676f7468726f75676867657461",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pairinglinkfromyourjournal": {
    resourceKey: "m77696e646f77732e75692e70616972696e676c696e6b66726f6d796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pairthispctoyourjournalto": {
    resourceKey: "m77696e646f77732e75692e70616972746869737063746f796f75726a6f75726e616c746f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pairtodelivertoyourjournal": {
    resourceKey: "m77696e646f77732e75692e70616972746f64656c69766572746f796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pairwithyourjournalfirst": {
    resourceKey: "m77696e646f77732e75692e7061697277697468796f75726a6f75726e616c6669727374",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.partvaultcantberead": {
    resourceKey: "m77696e646f77732e75692e706172747661756c7463616e74626572656164",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pausedhoursleft": {
    resourceKey: "m77696e646f77732e75692e706175736564686f7572736c656674",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.pausedhoursminutesleft": {
    resourceKey: "m77696e646f77732e75692e706175736564686f7572736d696e757465736c656674",
    formatIntent: "text",
    arguments: [
      { name: "hours", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "minutes", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.pausedlessthanaminuteleft": {
    resourceKey: "m77696e646f77732e75692e7061757365646c6573737468616e616d696e7574656c656674",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pausedminutesleft": {
    resourceKey: "m77696e646f77732e75692e7061757365646d696e757465736c656674",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.pauseduntilyouresume": {
    resourceKey: "m77696e646f77732e75692e706175736564756e74696c796f75726573756d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pausedwiththerestofthesolstone": {
    resourceKey: "m77696e646f77732e75692e70617573656477697468746865726573746f66746865736f6c73746f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pausedword": {
    resourceKey: "m77696e646f77732e75692e706175736564776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pausedxa7a9dc5b": {
    resourceKey: "m77696e646f77732e75692e706175736564786137613964633562",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pauseresume": {
    resourceKey: "m77696e646f77732e75692e7061757365726573756d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pausesallsources": {
    resourceKey: "m77696e646f77732e75692e706175736573616c6c736f7572636573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pendingcount": {
    resourceKey: "m77696e646f77732e75692e70656e64696e67636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.placeholder": {
    resourceKey: "m77696e646f77732e75692e706c616365686f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.placeholder2": {
    resourceKey: "m77696e646f77732e75692e706c616365686f6c64657232",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.pressyourshortcut": {
    resourceKey: "m77696e646f77732e75692e7072657373796f757273686f7274637574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.previewpaused": {
    resourceKey: "m77696e646f77732e75692e70726576696577706175736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.privacy": {
    resourceKey: "m77696e646f77732e75692e70726976616379",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.privatewindows": {
    resourceKey: "m77696e646f77732e75692e7072697661746577696e646f7773",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.progresstext": {
    resourceKey: "m77696e646f77732e75692e70726f677265737374657874",
    formatIntent: "text",
    arguments: [
      { name: "stepnum", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "totalsteps", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.quitsolstone": {
    resourceKey: "m77696e646f77732e75692e71756974736f6c73746f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.readytosetupword": {
    resourceKey: "m77696e646f77732e75692e7265616479746f7365747570776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.recent": {
    resourceKey: "m77696e646f77732e75692e726563656e74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.relaunchtoinstall": {
    resourceKey: "m77696e646f77732e75692e72656c61756e6368746f696e7374616c6c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.remove": {
    resourceKey: "m77696e646f77732e75692e72656d6f7665",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.removearg0": {
    resourceKey: "m77696e646f77732e75692e72656d6f766561726730",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.removex7e5608ab": {
    resourceKey: "m77696e646f77732e75692e72656d6f7665783765353630386162",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.restartintake": {
    resourceKey: "m77696e646f77732e75692e72657374617274696e74616b65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.retrying": {
    resourceKey: "m77696e646f77732e75692e7265747279696e67",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.saveacopyofrecentlogs": {
    resourceKey: "m77696e646f77732e75692e7361766561636f70796f66726563656e746c6f6773",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.savedonthisdevicearg0": {
    resourceKey: "m77696e646f77732e75692e73617665646f6e7468697364657669636561726730",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.savingonthisdevicearg0ofarg1": {
    resourceKey: "m77696e646f77732e75692e736176696e676f6e74686973646576696365617267306f6661726731",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arg1", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.screen": {
    resourceKey: "m77696e646f77732e75692e73637265656e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.screenalsoaddstheappsyouuse": {
    resourceKey: "m77696e646f77732e75692e73637265656e616c736f6164647374686561707073796f75757365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.screenarg0computersoundarg1micarg2desktopactivit": {
    resourceKey: "m77696e646f77732e75692e73637265656e61726730636f6d7075746572736f756e64617267316d6963617267326465736b746f7061637469766974",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arg1", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arg2", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "arg3", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.screenpreview": {
    resourceKey: "m77696e646f77732e75692e73637265656e70726576696577",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.screenshots": {
    resourceKey: "m77696e646f77732e75692e73637265656e73686f7473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.screenshotsalreadyinyourjournalarentbroughtinaga": {
    resourceKey: "m77696e646f77732e75692e73637265656e73686f7473616c7265616479696e796f75726a6f75726e616c6172656e7462726f75676874696e616761",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.screenshotsinjournal": {
    resourceKey: "m77696e646f77732e75692e73637265656e73686f7473696e6a6f75726e616c",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "done", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "total", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.screenshotsyoutakewhileitspauseddontcomein": {
    resourceKey: "m77696e646f77732e75692e73637265656e73686f7473796f7574616b657768696c65697473706175736564646f6e74636f6d65696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.segmentsthathavenotreachedyourjournal": {
    resourceKey: "m77696e646f77732e75692e7365676d656e747374686174686176656e6f7472656163686564796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.selecteddevice": {
    resourceKey: "m77696e646f77732e75692e73656c6563746564646576696365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.sendingtoyourjournal": {
    resourceKey: "m77696e646f77732e75692e73656e64696e67746f796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.sendingword": {
    resourceKey: "m77696e646f77732e75692e73656e64696e67776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.september": {
    resourceKey: "m77696e646f77732e75692e73657074656d626572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.set": {
    resourceKey: "m77696e646f77732e75692e736574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.settingupword": {
    resourceKey: "m77696e646f77732e75692e73657474696e677570776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.setupconnectionchanged": {
    resourceKey: "m77696e646f77732e75692e7365747570636f6e6e656374696f6e6368616e676564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.setupisbusytryagainina": {
    resourceKey: "m77696e646f77732e75692e7365747570697362757379747279616761696e696e61",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.setupprogresscouldnotbesaved": {
    resourceKey: "m77696e646f77732e75692e736574757070726f6772657373636f756c646e6f7462657361766564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.setupsequenceisunavailableinthisbuild": {
    resourceKey: "m77696e646f77732e75692e736574757073657175656e63656973756e617661696c61626c65696e746869736275696c64",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.setupunavailable": {
    resourceKey: "m77696e646f77732e75692e7365747570756e617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.sharesoundfromthiscomputer": {
    resourceKey: "m77696e646f77732e75692e7368617265736f756e6466726f6d74686973636f6d7075746572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.shareyourscreen": {
    resourceKey: "m77696e646f77732e75692e7368617265796f757273637265656e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.shortcut": {
    resourceKey: "m77696e646f77732e75692e73686f7274637574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.shortcutsetbutturnedoff": {
    resourceKey: "m77696e646f77732e75692e73686f72746375747365746275747475726e65646f6666",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.skip": {
    resourceKey: "m77696e646f77732e75692e736b6970",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.sofar": {
    resourceKey: "m77696e646f77732e75692e736f666172",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.solstoneappcantreadvault": {
    resourceKey: "m77696e646f77732e75692e736f6c73746f6e6561707063616e74726561647661756c74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.solstoneappcouldntsaveits": {
    resourceKey: "m77696e646f77732e75692e736f6c73746f6e65617070636f756c646e7473617665697473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.solstoneappdidntfindvault": {
    resourceKey: "m77696e646f77732e75692e736f6c73746f6e656170706469646e7466696e647661756c74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.solstoneapptakesnotesonevault": {
    resourceKey: "m77696e646f77732e75692e736f6c73746f6e6561707074616b65736e6f7465736f6e657661756c74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.solstonearg0installsthenexttimethesolstoneappsta": {
    resourceKey: "m77696e646f77732e75692e736f6c73746f6e6561726730696e7374616c6c737468656e65787474696d65746865736f6c73746f6e65617070737461",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.solstoneisavailable": {
    resourceKey: "m77696e646f77732e75692e736f6c73746f6e656973617661696c61626c65",
    formatIntent: "text",
    arguments: [
      { name: "v", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.solstoneisreadytoinstall": {
    resourceKey: "m77696e646f77732e75692e736f6c73746f6e6569737265616479746f696e7374616c6c",
    formatIntent: "text",
    arguments: [
      { name: "v", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.solstonereadyinstall": {
    resourceKey: "m77696e646f77732e75692e736f6c73746f6e657265616479696e7374616c6c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.somenotescouldntgointo": {
    resourceKey: "m77696e646f77732e75692e736f6d656e6f746573636f756c646e74676f696e746f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.somethingansweredpcatisnt": {
    resourceKey: "m77696e646f77732e75692e736f6d657468696e67616e7377657265647063617469736e74",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.somethingansweredpcthroughrelayisn": {
    resourceKey: "m77696e646f77732e75692e736f6d657468696e67616e73776572656470637468726f75676872656c617969736e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.somethingotherthanyourjournalansweredcompare": {
    resourceKey: "m77696e646f77732e75692e736f6d657468696e676f746865727468616e796f75726a6f75726e616c616e737765726564636f6d70617265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.somethingyouwereaddingdidntfinishsavingadditagai": {
    resourceKey: "m77696e646f77732e75692e736f6d657468696e67796f7577657265616464696e676469646e7466696e697368736176696e67616464697461676169",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.sourcesetupisunfinished": {
    resourceKey: "m77696e646f77732e75692e736f7572636573657475706973756e66696e6973686564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.startfromtoday": {
    resourceKey: "m77696e646f77732e75692e737461727466726f6d746f646179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.state": {
    resourceKey: "m77696e646f77732e75692e7374617465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.status": {
    resourceKey: "m77696e646f77732e75692e737461747573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.storage": {
    resourceKey: "m77696e646f77732e75692e73746f72616765",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.storagelocation": {
    resourceKey: "m77696e646f77732e75692e73746f726167656c6f636174696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.storeappsallappsfromthemicrosoft": {
    resourceKey: "m77696e646f77732e75692e73746f726561707073616c6c6170707366726f6d7468656d6963726f736f6674",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.storedlocally": {
    resourceKey: "m77696e646f77732e75692e73746f7265646c6f63616c6c79",
    formatIntent: "text",
    arguments: [
      { name: "value", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.storedonthispc": {
    resourceKey: "m77696e646f77732e75692e73746f7265646f6e746869737063",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.sync": {
    resourceKey: "m77696e646f77732e75692e73796e63",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.syncingtoyourjournal": {
    resourceKey: "m77696e646f77732e75692e73796e63696e67746f796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.addmissingparts": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e6164646d697373696e677061727473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.addmoreparts": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e6164646d6f72657061727473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.cancel": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e63616e63656c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.cancelimport": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e63616e63656c696d706f7274",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.cancelscan": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e63616e63656c7363616e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.chooseanotherfolder": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e63686f6f7365616e6f74686572666f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.choosearchives": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e63686f6f73656172636869766573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.chooseexporttoresume": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e63686f6f73656578706f7274746f726573756d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.choosefolder": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e63686f6f7365666f6c646572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.close": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e636c6f7365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.dismiss": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e6469736d697373",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.done": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e646f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.locateexport": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e6c6f636174656578706f7274",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.openreview": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e6f70656e726576696577",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.remove": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e72656d6f7665",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.removea11y": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e72656d6f766561313179",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.action.rescantoresume": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e72657363616e746f726573756d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.scanagain": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e7363616e616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.scanexport": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e7363616e6578706f7274",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.startfreshscan": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e737461727466726573687363616e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.stophere": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e73746f7068657265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.tryagain": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.action.viewinjournal": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e616374696f6e2e76696577696e6a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.availability.featuredisabled": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e617661696c6162696c6974792e6665617475726564697361626c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.availability.markunconfirmed": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e617661696c6162696c6974792e6d61726b756e636f6e6669726d6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.availability.offline": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e617661696c6162696c6974792e6f66666c696e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.availability.serviceunavailable": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e617661696c6162696c6974792e73657276696365756e617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.availability.unpaired": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e617661696c6162696c6974792e756e706169726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.cancelconfirm.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c636f6e6669726d2e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.cancelconfirm.keepgoing": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c636f6e6669726d2e6b656570676f696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.cancelconfirm.matched": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c636f6e6669726d2e6d617463686564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.cancelconfirm.received": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c636f6e6669726d2e7265636569766564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.cancelconfirm.remaining": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c636f6e6669726d2e72656d61696e696e67",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.cancelconfirm.stop": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c636f6e6669726d2e73746f70",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.cancelconfirm.untouched": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c636f6e6669726d2e756e746f7563686564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.cancelled.bodynone": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c6c65642e626f64796e6f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.cancelled.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c6c65642e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.cancelled.nomore": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c6c65642e6e6f6d6f7265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.cancelled.received": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c6c65642e7265636569766564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.cancelled.stoppedheading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e63616e63656c6c65642e73746f7070656468656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.completed.availability": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e617661696c6162696c697479",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.localdups": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e6c6f63616c64757073",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.maincopyplain": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e6d61696e636f7079706c61696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.completed.maincopyreceived": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e6d61696e636f70797265636569766564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.completed.matched.allbody": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e6d6174636865642e616c6c626f6479",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.matched.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e6d6174636865642e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.completed.matched.partialbody": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e6d6174636865642e7061727469616c626f6479",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.otherleftout": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e6f746865726c6566746f7574",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.othermatched": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e6f746865726d617463686564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.othersuppressed": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e6f7468657273757070726573736564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.received.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e72656365697665642e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.completed.received.plain": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e72656365697665642e706c61696e",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.received.single": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e72656365697665642e73696e676c65",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "date", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.received.span": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e72656365697665642e7370616e",
    formatIntent: "text",
    arguments: [
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "earliest", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "latest", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.stayedout.allleftout": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e7374617965646f75742e616c6c6c6566746f7574",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.stayedout.allsuppressed": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e7374617965646f75742e616c6c73757070726573736564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.completed.stayedout.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e636f6d706c657465642e7374617965646f75742e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.destination": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e64657374696e6174696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.details.leftoutreceipt": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e64657461696c732e6c6566746f757472656365697074",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.details.linked": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e64657461696c732e6c696e6b6564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.details.localdups": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e64657461696c732e6c6f63616c64757073",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.details.otherleftout": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e64657461696c732e6f746865726c6566746f7574",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.details.summary": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e64657461696c732e73756d6d617279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.details.suppressed": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e64657461696c732e73757070726573736564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.details.unreadable": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e64657461696c732e756e7265616461626c65",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.details.unsupported": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e64657461696c732e756e737570706f72746564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.discovery.a11y.scanphotos": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e646973636f766572792e613131792e7363616e70686f746f73",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.discovery.action.scanphotos": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e646973636f766572792e616374696f6e2e7363616e70686f746f73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.discovery.guarantee": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e646973636f766572792e67756172616e746565",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.discovery.kindphotos": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e646973636f766572792e6b696e6470686f746f73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.discovery.kindphotosmixedexport": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e646973636f766572792e6b696e6470686f746f736d697865646578706f7274",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.discovery.kindphotosmixedzip": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e646973636f766572792e6b696e6470686f746f736d697865647a6970",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.discovery.mixedcaveat": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e646973636f766572792e6d69786564636176656174",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.discovery.reasonphotos": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e646973636f766572792e726561736f6e70686f746f73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.discovery.reasonphotosgroup": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e646973636f766572792e726561736f6e70686f746f7367726f7570",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.empty.noeligible.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e656d7074792e6e6f656c696769626c652e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.empty.noeligible.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e656d7074792e6e6f656c696769626c652e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.empty.nomemorable.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e656d7074792e6e6f6d656d6f7261626c652e626f6479",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.empty.nomemorable.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e656d7074792e6e6f6d656d6f7261626c652e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.empty.nophotos.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e656d7074792e6e6f70686f746f732e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.empty.nophotos.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e656d7074792e6e6f70686f746f732e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.archive.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e617263686976652e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.archive.bodypartial": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e617263686976652e626f64797061727469616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.archive.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e617263686976652e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.encrypted.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e656e637279707465642e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.encrypted.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e656e637279707465642e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.folder.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e666f6c6465722e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.folder.bodypartial": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e666f6c6465722e626f64797061727469616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.folder.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e666f6c6465722e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.generic.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e67656e657269632e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.generic.bodypartial": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e67656e657269632e626f64797061727469616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.generic.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e67656e657269632e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.limit.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e6c696d69742e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.limit.bodypartial": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e6c696d69742e626f64797061727469616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.limit.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e6c696d69742e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.limittgz.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e6c696d697474677a2e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.limittgz.bodypartial": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e6c696d697474677a2e626f64797061727469616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.limittgz.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e6c696d697474677a2e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.space.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e73706163652e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.space.bodypartial": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e73706163652e626f64797061727469616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.failed.space.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e6661696c65642e73706163652e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.how.b1": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e686f772e6231",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.how.b2": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e686f772e6232",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.how.b3": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e686f772e6233",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.how.b4": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e686f772e6234",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.how.b5": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e686f772e6235",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.how.b6": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e686f772e6236",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.how.b7": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e686f772e6237",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.how.trigger": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e686f772e74726967676572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.changedheading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6368616e67656468656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.changedscanbody": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6368616e6765647363616e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.changedtransferbody": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6368616e6765647472616e73666572626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.errorbodyinplace": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6572726f72626f6479696e706c616365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.errorbodyrechoose": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6572726f72626f6479726563686f6f7365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.journalerror.title": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6a6f75726e616c6572726f722e7469746c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.missingbody": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6d697373696e67626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.missingheading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6d697373696e6768656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.offlineautobody": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6f66666c696e656175746f626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.offlineautoheading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6f66666c696e656175746f68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.offlinemanualheading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6f66666c696e656d616e75616c68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.offlinemanualinplacebody": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6f66666c696e656d616e75616c696e706c616365626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.offlinemanualrechoosebody": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e6f66666c696e656d616e75616c726563686f6f7365626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.restartbodyinplace": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e72657374617274626f6479696e706c616365",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.interrupted.restartbodyrechoose": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e72657374617274626f6479726563686f6f7365",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.interrupted.restartbodyunknown": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e72657374617274626f6479756e6b6e6f776e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.restartheadingcounts": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e7265737461727468656164696e67636f756e7473",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "doneDisplay", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "totalDisplay", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.interrupted.restartheadingplain": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e7265737461727468656164696e67706c61696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.scanbody": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e7363616e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.interrupted.scanheading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e696e7465727275707465642e7363616e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.issue.cloud.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e636c6f75642e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.issue.cloud.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e636c6f75642e68656164696e67",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.issue.gap.bodyplural": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e6761702e626f6479706c7572616c",
    formatIntent: "text",
    arguments: [
      { name: "missing", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.issue.gap.bodysingular": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e6761702e626f647973696e67756c6172",
    formatIntent: "text",
    arguments: [
      { name: "missing", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.issue.gap.headingplural": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e6761702e68656164696e67706c7572616c",
    formatIntent: "text",
    arguments: [
      { name: "missing", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.issue.gap.headingsingular": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e6761702e68656164696e6773696e67756c6172",
    formatIntent: "text",
    arguments: [
      { name: "missing", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.issue.location.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e6c6f636174696f6e2e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.issue.location.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e6c6f636174696f6e2e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.issue.mixed.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e6d697865642e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.issue.mixed.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e6d697865642e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.issue.notphotos.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e6e6f7470686f746f732e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.issue.notphotos.bodysuggested": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e6e6f7470686f746f732e626f6479737567676573746564",
    formatIntent: "text",
    arguments: [
      { name: "kind", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.issue.notphotos.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e6e6f7470686f746f732e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.issue.pickerlimit.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e7069636b65726c696d69742e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.issue.pickerlimit.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e7069636b65726c696d69742e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.issue.unreadable.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e756e7265616461626c652e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.issue.unreadable.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e69737375652e756e7265616461626c652e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.picker.helper": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7069636b65722e68656c706572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.preparing.archives": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e707265706172696e672e6172636869766573",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "size", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.preparing.folder": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e707265706172696e672e666f6c646572",
    formatIntent: "text",
    arguments: [
      { name: "folder", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.preparing.tgznote": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e707265706172696e672e74677a6e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.preparing.unknowntotal": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e707265706172696e672e756e6b6e6f776e746f74616c",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "parts", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.prescan.disclosure": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7072657363616e2e646973636c6f73757265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.recap.leftout": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e72656361702e6c6566746f7574",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.recap.matched": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e72656361702e6d617463686564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.recap.none": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e72656361702e6e6f6e65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.recap.received": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e72656361702e7265636569766564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.recap.suppressed": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e72656361702e73757070726573736564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.review.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7265766965772e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.review.bodyresuming": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7265766965772e626f6479726573756d696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.review.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7265766965772e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.review.headingresuming": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7265766965772e68656164696e67726573756d696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.scan.localdetail": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7363616e2e6c6f63616c64657461696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.scan.localheading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7363616e2e6c6f63616c68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.scan.partcounter": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7363616e2e70617274636f756e746572",
    formatIntent: "text",
    arguments: [
      { name: "done", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "total", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.scan.photoschecked": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7363616e2e70686f746f73636865636b6564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.scan.photosfound": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7363616e2e70686f746f73666f756e64",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.scan.selectingdetail": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7363616e2e73656c656374696e6764657461696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.scan.selectingheading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7363616e2e73656c656374696e6768656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.scan.unreadableskipped": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7363616e2e756e7265616461626c65736b6970706564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.scan.unsupportedskipped": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7363616e2e756e737570706f72746564736b6970706564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.tile.attention": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e74696c652e617474656e74696f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.tile.paused": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e74696c652e706175736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.tile.review": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e74696c652e726576696577",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.tile.scanning": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e74696c652e7363616e6e696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.tile.scanningword": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e74696c652e7363616e6e696e67776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.tile.sending": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e74696c652e73656e64696e67",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "doneDisplay", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "totalDisplay", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.transfer.arrived": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7472616e736665722e61727269766564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.transfer.availability": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7472616e736665722e617661696c6162696c697479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.transfer.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7472616e736665722e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.transfer.linked": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7472616e736665722e6c696e6b6564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.transfer.progressarrived": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7472616e736665722e70726f677265737361727269766564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "doneDisplay", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "totalDisplay", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.transfer.progressfinished": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7472616e736665722e70726f677265737366696e6973686564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "doneDisplay", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "totalDisplay", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.transfer.tgznote": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7472616e736665722e74677a6e6f7465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.transfer.unreadableskipped": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7472616e736665722e756e7265616461626c65736b6970706564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.transfer.unsupportedskipped": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e7472616e736665722e756e737570706f72746564736b6970706564",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
      { name: "display", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.takeoutphotos.unsupported.body": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e756e737570706f727465642e626f6479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.takeoutphotos.unsupported.heading": {
    resourceKey: "m77696e646f77732e75692e74616b656f757470686f746f732e756e737570706f727465642e68656164696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.text": {
    resourceKey: "m77696e646f77732e75692e74657874",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "value2", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.text3": {
    resourceKey: "m77696e646f77732e75692e7465787433",
    formatIntent: "text",
    arguments: [
      { name: "name", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "name2", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "value3", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "value4", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.text6": {
    resourceKey: "m77696e646f77732e75692e7465787436",
    formatIntent: "text",
    arguments: [
      { name: "status", type: "string", min: null, max: null, numericStyle: "ungrouped" },
      { name: "reason", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.textcontent": {
    resourceKey: "m77696e646f77732e75692e74657874636f6e74656e74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.textcontent2": {
    resourceKey: "m77696e646f77732e75692e74657874636f6e74656e7432",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.textcontent4": {
    resourceKey: "m77696e646f77732e75692e74657874636f6e74656e7434",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.textcontent5": {
    resourceKey: "m77696e646f77732e75692e74657874636f6e74656e7435",
    formatIntent: "text",
    arguments: [
      { name: "level", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.textfilestxt": {
    resourceKey: "m77696e646f77732e75692e7465787466696c6573747874",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thatcomboisinusebyanother": {
    resourceKey: "m77696e646f77732e75692e74686174636f6d626f6973696e7573656279616e6f74686572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thatdidnotfinish": {
    resourceKey: "m77696e646f77732e75692e746861746469646e6f7466696e697368",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thatfolderisntobsidianvault": {
    resourceKey: "m77696e646f77732e75692e74686174666f6c64657269736e746f6273696469616e7661756c74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thatfoldersnamecant": {
    resourceKey: "m77696e646f77732e75692e74686174666f6c646572736e616d6563616e74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thatpairinglinkisntonethe": {
    resourceKey: "m77696e646f77732e75692e7468617470616972696e676c696e6b69736e746f6e65746865",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thearg0folderisntonthispcanymore": {
    resourceKey: "m77696e646f77732e75692e74686561726730666f6c64657269736e746f6e746869737063616e796d6f7265",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.thecopyisalreadygonesothisonlyclearsitfromhere": {
    resourceKey: "m77696e646f77732e75692e746865636f70796973616c7265616479676f6e65736f746869736f6e6c79636c65617273697466726f6d68657265",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thecopyonthisdeviceismissing": {
    resourceKey: "m77696e646f77732e75692e746865636f70796f6e7468697364657669636569736d697373696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thedownloaddidnotfinish": {
    resourceKey: "m77696e646f77732e75692e746865646f776e6c6f61646469646e6f7466696e697368",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thelast30days": {
    resourceKey: "m77696e646f77732e75692e7468656c617374333064617973",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thelast6months": {
    resourceKey: "m77696e646f77732e75692e7468656c617374366d6f6e746873",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thelastcheckforupdatesfailed": {
    resourceKey: "m77696e646f77732e75692e7468656c617374636865636b666f72757064617465736661696c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thelastyear": {
    resourceKey: "m77696e646f77732e75692e7468656c61737479656172",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thepairingwindowclosedgetanew": {
    resourceKey: "m77696e646f77732e75692e74686570616972696e6777696e646f77636c6f736564676574616e6577",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thereisntenoughroomonthisdevice": {
    resourceKey: "m77696e646f77732e75692e746865726569736e74656e6f756768726f6f6d6f6e74686973646576696365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.theserulesareactivenowbutcouldn": {
    resourceKey: "m77696e646f77732e75692e746865736572756c65736172656163746976656e6f77627574636f756c646e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thesolstoneappusesonemicrophoneat": {
    resourceKey: "m77696e646f77732e75692e746865736f6c73746f6e65617070757365736f6e656d6963726f70686f6e656174",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thetopenabledmicrophoneisuseduse": {
    resourceKey: "m77696e646f77732e75692e746865746f70656e61626c65646d6963726f70686f6e65697375736564757365",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.theupdatecouldntbeinstalled": {
    resourceKey: "m77696e646f77732e75692e746865757064617465636f756c646e746265696e7374616c6c6564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisbuildcantupdateitself": {
    resourceKey: "m77696e646f77732e75692e746869736275696c6463616e74757064617465697473656c66",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisconnectioncouldnotbesavedtry": {
    resourceKey: "m77696e646f77732e75692e74686973636f6e6e656374696f6e636f756c646e6f7462657361766564747279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisconnectioncouldnotfinishtryagain": {
    resourceKey: "m77696e646f77732e75692e74686973636f6e6e656374696f6e636f756c646e6f7466696e697368747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisconnectioncouldnotfinishtryagain2": {
    resourceKey: "m77696e646f77732e75692e74686973636f6e6e656374696f6e636f756c646e6f7466696e697368747279616761696e32",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thiscouldntbereadadditagain": {
    resourceKey: "m77696e646f77732e75692e74686973636f756c646e746265726561646164646974616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisdevicecantconvertthisphoto": {
    resourceKey: "m77696e646f77732e75692e7468697364657669636563616e74636f6e766572747468697370686f746f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisdevicecouldntopenitssaved": {
    resourceKey: "m77696e646f77732e75692e74686973646576696365636f756c646e746f70656e6974737361766564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisdeviceisnotpairedwithyourjournalimportswaith": {
    resourceKey: "m77696e646f77732e75692e7468697364657669636569736e6f7470616972656477697468796f75726a6f75726e616c696d706f7274737761697468",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisdeviceisntonanetwork": {
    resourceKey: "m77696e646f77732e75692e7468697364657669636569736e746f6e616e6574776f726b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisjournallinkisntvalid": {
    resourceKey: "m77696e646f77732e75692e746869736a6f75726e616c6c696e6b69736e7476616c6964",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thislinkcouldnotbedismissedtry": {
    resourceKey: "m77696e646f77732e75692e746869736c696e6b636f756c646e6f7462656469736d6973736564747279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thislinkcouldnotbeusedtry": {
    resourceKey: "m77696e646f77732e75692e746869736c696e6b636f756c646e6f74626575736564747279",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thislistappliestoactivitytoo": {
    resourceKey: "m77696e646f77732e75692e746869736c6973746170706c696573746f6163746976697479746f6f",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisonlytakesamoment": {
    resourceKey: "m77696e646f77732e75692e746869736f6e6c7974616b6573616d6f6d656e74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thispc": {
    resourceKey: "m77696e646f77732e75692e746869737063",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thispccantconnecttoyour": {
    resourceKey: "m77696e646f77732e75692e74686973706363616e74636f6e6e656374746f796f7572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thispccouldntworkoutyour": {
    resourceKey: "m77696e646f77732e75692e746869737063636f756c646e74776f726b6f7574796f7572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisreadsthewindowtitleandmatches": {
    resourceKey: "m77696e646f77732e75692e74686973726561647374686577696e646f777469746c65616e646d617463686573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisremovesthecopyonthisdevicesoitwontreachyourj": {
    resourceKey: "m77696e646f77732e75692e7468697372656d6f766573746865636f70796f6e74686973646576696365736f6974776f6e747265616368796f75726a",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisremovesthecopyonthisdeviceyourjournalmaystil": {
    resourceKey: "m77696e646f77732e75692e7468697372656d6f766573746865636f70796f6e74686973646576696365796f75726a6f75726e616c6d61797374696c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thissetuplinkcouldnotbeused": {
    resourceKey: "m77696e646f77732e75692e7468697373657475706c696e6b636f756c646e6f74626575736564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisstepcouldnotfinishtryagain": {
    resourceKey: "m77696e646f77732e75692e7468697373746570636f756c646e6f7466696e697368747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.thisstepcouldntfinishtryagain": {
    resourceKey: "m77696e646f77732e75692e7468697373746570636f756c646e7466696e697368747279616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.titlekeywords": {
    resourceKey: "m77696e646f77732e75692e7469746c656b6579776f726473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.titlekeywordtoexclude": {
    resourceKey: "m77696e646f77732e75692e7469746c656b6579776f7264746f6578636c756465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.toolargebring": {
    resourceKey: "m77696e646f77732e75692e746f6f6c617267656272696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.trynow": {
    resourceKey: "m77696e646f77732e75692e7472796e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.trynowarg0": {
    resourceKey: "m77696e646f77732e75692e7472796e6f7761726730",
    formatIntent: "text",
    arguments: [
      { name: "arg0", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.tryopeningthelinkagain": {
    resourceKey: "m77696e646f77732e75692e7472796f70656e696e677468656c696e6b616761696e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.turningoffstopsbringingchangeswhat": {
    resourceKey: "m77696e646f77732e75692e7475726e696e676f666673746f70736272696e67696e676368616e67657377686174",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.turnitonanytime": {
    resourceKey: "m77696e646f77732e75692e7475726e69746f6e616e7974696d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.turnoff": {
    resourceKey: "m77696e646f77732e75692e7475726e6f6666",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.turnon": {
    resourceKey: "m77696e646f77732e75692e7475726e6f6e",
    formatIntent: "text",
    arguments: [
      { name: "accessiblename", type: "string", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.unavailable": {
    resourceKey: "m77696e646f77732e75692e756e617661696c61626c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.unavailableword": {
    resourceKey: "m77696e646f77732e75692e756e617661696c61626c65776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.unknown": {
    resourceKey: "m77696e646f77732e75692e756e6b6e6f776e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.unknownjournals": {
    resourceKey: "m77696e646f77732e75692e756e6b6e6f776e6a6f75726e616c73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.untiliresume": {
    resourceKey: "m77696e646f77732e75692e756e74696c69726573756d65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.usethislink": {
    resourceKey: "m77696e646f77732e75692e757365746869736c696e6b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.usevault": {
    resourceKey: "m77696e646f77732e75692e7573657661756c74",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.value15minutes": {
    resourceKey: "m77696e646f77732e75692e76616c756531356d696e75746573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.value1hour": {
    resourceKey: "m77696e646f77732e75692e76616c756531686f7572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.value30minutes": {
    resourceKey: "m77696e646f77732e75692e76616c756533306d696e75746573",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.vaults": {
    resourceKey: "m77696e646f77732e75692e7661756c7473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.vaultscomputer": {
    resourceKey: "m77696e646f77732e75692e7661756c7473636f6d7075746572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.vaultwithnamealreadyjournal": {
    resourceKey: "m77696e646f77732e75692e7661756c74776974686e616d65616c72656164796a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.viewdetails": {
    resourceKey: "m77696e646f77732e75692e7669657764657461696c73",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.waiting": {
    resourceKey: "m77696e646f77732e75692e77616974696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.waitingforajournalupdateyourscreenshotswaitonthi": {
    resourceKey: "m77696e646f77732e75692e77616974696e67666f72616a6f75726e616c757064617465796f757273637265656e73686f7473776169746f6e746869",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.waitingforyouranswer": {
    resourceKey: "m77696e646f77732e75692e77616974696e67666f72796f7572616e73776572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.waitingforyoutoconfirmyourjournalsmark": {
    resourceKey: "m77696e646f77732e75692e77616974696e67666f72796f75746f636f6e6669726d796f75726a6f75726e616c736d61726b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.waitingjournalupdate": {
    resourceKey: "m77696e646f77732e75692e77616974696e676a6f75726e616c757064617465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.waitingreachjournal": {
    resourceKey: "m77696e646f77732e75692e77616974696e6772656163686a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.waitingsynccount": {
    resourceKey: "m77696e646f77732e75692e77616974696e6773796e63636f756e74",
    formatIntent: "cardinal",
    selectorVar: "count",
    arguments: [
      { name: "count", type: "cardinal", min: null, max: null, numericStyle: "ungrouped" },
    ],
  },
  "windows.ui.waitingtogotoyourjournal": {
    resourceKey: "m77696e646f77732e75692e77616974696e67746f676f746f796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.waitingtogotoyourjournalx5d789db5": {
    resourceKey: "m77696e646f77732e75692e77616974696e67746f676f746f796f75726a6f75726e616c783564373839646235",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.waitingtosync": {
    resourceKey: "m77696e646f77732e75692e77616974696e67746f73796e63",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.waitingword": {
    resourceKey: "m77696e646f77732e75692e77616974696e67776f7264",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.whatanswered": {
    resourceKey: "m77696e646f77732e75692e77686174616e737765726564",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.whatiswaiting": {
    resourceKey: "m77696e646f77732e75692e77686174697377616974696e67",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.whatsalreadyinyourjournalstayswhenyoupauseorturn": {
    resourceKey: "m77696e646f77732e75692e7768617473616c7265616479696e796f75726a6f75726e616c73746179737768656e796f7570617573656f727475726e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.whatyousharestaysonthispc": {
    resourceKey: "m77696e646f77732e75692e77686174796f75736861726573746179736f6e746869737063",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.whatyouturnongoesintoyour": {
    resourceKey: "m77696e646f77732e75692e77686174796f757475726e6f6e676f6573696e746f796f7572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.whilethisisonthesolstoneapptakesinsoundandallofi": {
    resourceKey: "m77696e646f77732e75692e7768696c657468697369736f6e746865736f6c73746f6e6561707074616b6573696e736f756e64616e64616c6c6f6669",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.whilethisisonthesolstoneapptakesinthescreenshots": {
    resourceKey: "m77696e646f77732e75692e7768696c657468697369736f6e746865736f6c73746f6e6561707074616b6573696e74686573637265656e73686f7473",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.whilethisisonthesolstoneapptakesinwhatsonyourscr": {
    resourceKey: "m77696e646f77732e75692e7768696c657468697369736f6e746865736f6c73746f6e6561707074616b6573696e77686174736f6e796f7572736372",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.windowsfromtheseappsneverreachyour": {
    resourceKey: "m77696e646f77732e75692e77696e646f777366726f6d7468657365617070736e657665727265616368796f7572",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.windowswhosetitlecontainsawordyou": {
    resourceKey: "m77696e646f77732e75692e77696e646f777377686f73657469746c65636f6e7461696e7361776f7264796f75",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.withactivity": {
    resourceKey: "m77696e646f77732e75692e776974686163746976697479",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.withcomputersound": {
    resourceKey: "m77696e646f77732e75692e77697468636f6d7075746572736f756e64",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yesterday": {
    resourceKey: "m77696e646f77732e75692e796573746572646179",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.youcanturneachsourceonor": {
    resourceKey: "m77696e646f77732e75692e796f7563616e7475726e65616368736f757263656f6e6f72",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.youchoosewhichsourcesareon": {
    resourceKey: "m77696e646f77732e75692e796f7563686f6f73657768696368736f75726365736172656f6e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.youllseehowmanyscreenshotstherearebeforeanycomei": {
    resourceKey: "m77696e646f77732e75692e796f756c6c736565686f776d616e7973637265656e73686f747374686572656172656265666f7265616e79636f6d6569",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yourjournal": {
    resourceKey: "m77696e646f77732e75692e796f75726a6f75726e616c",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yourjournalcanttakethiskindoffile": {
    resourceKey: "m77696e646f77732e75692e796f75726a6f75726e616c63616e7474616b65746869736b696e646f6666696c65",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yourjournalcouldntacceptthis": {
    resourceKey: "m77696e646f77732e75692e796f75726a6f75726e616c636f756c646e7461636365707474686973",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yourjournaldoesntsupportthismove": {
    resourceKey: "m77696e646f77732e75692e796f75726a6f75726e616c646f65736e74737570706f7274746869736d6f7665",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yourjournalneedsanewlink": {
    resourceKey: "m77696e646f77732e75692e796f75726a6f75726e616c6e65656473616e65776c696e6b",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yourjournalnotsetupyet": {
    resourceKey: "m77696e646f77732e75692e796f75726a6f75726e616c6e6f747365747570796574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yourjournalopenedbutsetupprogresscould": {
    resourceKey: "m77696e646f77732e75692e796f75726a6f75726e616c6f70656e6564627574736574757070726f6772657373636f756c64",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yourjournalshowsthissamemarkbeside": {
    resourceKey: "m77696e646f77732e75692e796f75726a6f75726e616c73686f77737468697373616d656d61726b626573696465",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yourjournalsmarkunavailablerightnow": {
    resourceKey: "m77696e646f77732e75692e796f75726a6f75726e616c736d61726b756e617661696c61626c6572696768746e6f77",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yourjournalstoppedacceptingthisdeviceimportswait": {
    resourceKey: "m77696e646f77732e75692e796f75726a6f75726e616c73746f70706564616363657074696e6774686973646576696365696d706f72747377616974",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yourshortcut": {
    resourceKey: "m77696e646f77732e75692e796f757273686f7274637574",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.ui.yousaidthismarkdoesntmatch": {
    resourceKey: "m77696e646f77732e75692e796f7573616964746869736d61726b646f65736e746d61746368",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.updates.lastcheckedunknown": {
    resourceKey: "m77696e646f77732e757064617465732e6c617374636865636b6564756e6b6e6f776e",
    formatIntent: "text",
    arguments: [
    ],
  },
  "windows.window.exitfullscreen": {
    resourceKey: "m77696e646f77732e77696e646f772e6578697466756c6c73637265656e",
    formatIntent: "text",
    arguments: [
    ],
  },
};

const BUNDLES = new Map();

function getBundle(locale, useIsolating) {
  const cacheKey = `${locale}:${useIsolating}`;
  let bundle = BUNDLES.get(cacheKey);
  if (!bundle) {
    const locInfo = LOCALES[locale];
    if (!locInfo) throw new Error(`Unknown locale: ${locale}`);
    const ftlSource = CATALOGS[locale];
    if (ftlSource === undefined) throw new Error(`Unknown catalog: ${locale}`);
    const resource = new FluentResource(ftlSource);
    bundle = new FluentBundle(locInfo.bundleLocale, { useIsolating });
    const errors = bundle.addResource(resource);
    if (errors.length > 0) throw new Error(`FTL errors: ${errors.join(", ")}`);
    BUNDLES.set(cacheKey, bundle);
  }
  return bundle;
}

export function render(locale, messageId, args = [], { useIsolating = true } = {}) {
  if (typeof useIsolating !== "boolean") throw new Error("Expected boolean useIsolating");
  const locInfo = LOCALES[locale];
  if (!locInfo) throw new Error(`Unknown locale: ${locale}`);

  const msgInfo = MESSAGES[messageId];
  if (!msgInfo) throw new Error(`Unknown message: ${messageId}`);

  const seen = new Set();
  for (const [k] of args) {
    if (seen.has(k)) throw new Error(`Duplicate argument: ${k}`);
    seen.add(k);
  }

  const declaredMap = new Map(msgInfo.arguments.map(a => [a.name, a]));
  for (const [k] of args) {
    if (!declaredMap.has(k)) throw new Error(`Unknown argument: ${k}`);
  }
  for (const k of declaredMap.keys()) {
    if (!seen.has(k)) throw new Error(`Missing argument: ${k}`);
  }

  const fArgs = {};
  let selectedVariant = msgInfo.enumDefault || null;

  for (const [k, v] of args) {
    const spec = declaredMap.get(k);
    if (spec.type === "string") {
      if (typeof v !== "string") throw new Error(`Expected string for ${k}`);
      if (msgInfo.formatIntent === "enum" && msgInfo.selectorVar === k) {
        if (msgInfo.enumValues.includes(v)) {
          selectedVariant = v;
        } else {
          selectedVariant = msgInfo.enumDefault;
        }
      }
      fArgs[k] = v;
    } else if (spec.type === "boolean") {
      if (typeof v !== "boolean") throw new Error(`Expected boolean for ${k}`);
      fArgs[k] = v ? "true" : "false";
    } else if (spec.type === "integer") {
      if (v && typeof v === "object" && v.type === "cardinal") throw new Error(`Expected integer, got cardinal for ${k}`);
      const num = (v && typeof v === "object" && v.type === "integer") ? v.value : v;
      if (typeof num !== "number" && typeof num !== "bigint") throw new Error(`Expected number for ${k}`);
      if (typeof num === "number" && (!Number.isFinite(num) || !Number.isInteger(num))) throw new Error(`Expected integer number for ${k}`);
      const nVal = BigInt(num);
      const minVal = spec.min !== null ? BigInt(spec.min) : -9007199254740991n;
      const maxVal = spec.max !== null ? BigInt(spec.max) : 9007199254740991n;
      const effMin = minVal < -9007199254740991n ? -9007199254740991n : minVal;
      const effMax = maxVal > 9007199254740991n ? 9007199254740991n : maxVal;
      if (nVal < effMin || nVal > effMax) throw new Error(`Out of range for ${k}`);
      fArgs[k] = Number(nVal);
    } else if (spec.type === "cardinal") {
      if (v && typeof v === "object" && v.type === "integer") throw new Error(`Expected cardinal, got integer for ${k}`);
      const num = (v && typeof v === "object" && v.type === "cardinal") ? v.value : v;
      if (typeof num !== "number" && typeof num !== "bigint") throw new Error(`Expected number for ${k}`);
      if (typeof num === "number" && (!Number.isFinite(num) || !Number.isInteger(num))) throw new Error(`Expected integer number for ${k}`);
      const nVal = BigInt(num);
      const minVal = spec.min !== null ? BigInt(spec.min) : -2147483648n;
      const maxVal = spec.max !== null ? BigInt(spec.max) : 2147483647n;
      const effMin = minVal < -2147483648n ? -2147483648n : minVal;
      const effMax = maxVal > 2147483647n ? 2147483647n : maxVal;
      if (nVal < effMin || nVal > effMax) throw new Error(`Out of range for ${k}`);
      fArgs[k] = Number(nVal);
    }
  }

  if (msgInfo.formatIntent === "cardinal") {
    const select = CATEGORIES[locInfo.cardinal];
    fArgs.i18nCategory = select ? select(Math.abs(fArgs[msgInfo.selectorVar])) : "other";
    for (const name of msgInfo.inlineSelectors || []) {
      fArgs["i18nCategory-" + name] = select ? select(Math.abs(fArgs[name])) : "other";
    }
  }

  const bundle = getBundle(locale, useIsolating);

  const targetKey = msgInfo.formatIntent === "enum" ? (msgInfo.variantKeys[selectedVariant] || msgInfo.defaultKey) : msgInfo.resourceKey;
  const message = bundle.getMessage(targetKey);
  if (!message || !message.value) throw new Error(`Message not found: ${targetKey}`);

  const formatErrors = [];
  const output = bundle.formatPattern(message.value, fArgs, formatErrors);
  if (formatErrors.length > 0) throw new Error(`Format error: ${formatErrors.join(", ")}`);
  return output;
}

const DEFAULT_LOCALE_FALLBACK = "en-US";
const Q_VALUE_RE = /^(?:0(?:\.[0-9]{0,3})?|1(?:\.0{0,3})?)$/;
const ES_419_REGIONS = new Set([
  "AR", "BO", "BR", "BZ", "CL", "CO", "CR", "CU", "DO", "EC", "GT", "HN",
  "JP", "MX", "NI", "PA", "PE", "PR", "PY", "SV", "US", "UY", "VE",
]);
const SIBLING_LOCALES = {
  "es": "es-419",
  "es-es": "es-419",
  "es-latn": "es-419",
  "es-latn-es": "es-419",
};

function parseLocaleTag(tag) {
  if (typeof tag !== "string") return null;
  const trimmed = tag.trim();
  if (!trimmed || trimmed === "*") return null;
  try {
    const normalized = trimmed.replace(/_/g, "-");
    const loc = new Intl.Locale(normalized);
    if (!loc.language || loc.language.toLowerCase() === "und") return null;
    const max = loc.maximize();
    return {
      rawLower: trimmed.toLowerCase(),
      normalizedLower: normalized.toLowerCase(),
      baseLower: loc.baseName.toLowerCase(),
      lang: loc.language.toLowerCase(),
      script: loc.script ? loc.script.toLowerCase() : "",
      region: loc.region ? loc.region.toUpperCase() : "",
      maxScript: max.script ? max.script.toLowerCase() : "",
    };
  } catch {
    return null;
  }
}

function parseAcceptLanguageHeader(header) {
  if (typeof header !== "string" || !header.trim()) return [];
  const entries = [];
  const parts = header.split(",");
  for (let index = 0; index < parts.length; index++) {
    const rawPart = parts[index].trim();
    if (!rawPart) continue;
    const segments = rawPart.split(";");
    const tag = segments[0].trim();
    if (!tag || tag === "*") continue;
    let q = 1;
    let sawQ = false;
    let valid = true;
    for (let i = 1; i < segments.length; i++) {
      const param = segments[i].trim();
      if (!param) { valid = false; break; }
      const eq = param.indexOf("=");
      if (eq === -1) { valid = false; break; }
      const name = param.slice(0, eq);
      const value = param.slice(eq + 1);
      if ((name !== "q" && name !== "Q") || sawQ || !Q_VALUE_RE.test(value)) {
        valid = false;
        break;
      }
      sawQ = true;
      q = Number(value);
    }
    if (!valid || !(q > 0)) continue;
    entries.push({ tag, q, index });
  }
  entries.sort((a, b) => (b.q - a.q) || (a.index - b.index));
  return entries;
}

function compilePackagedLocales(packaged) {
  const list = [];
  const byLower = new Map();
  for (const item of packaged) {
    if (typeof item !== "string" || !item) continue;
    const lower = item.toLowerCase();
    if (byLower.has(lower)) continue;
    byLower.set(lower, item);
    list.push({ tag: item, lower, parsed: parseLocaleTag(item) });
  }
  return { list, byLower };
}

function matchSingleLocale(rawTag, compiled, state) {
  const trimmed = rawTag.trim();
  if (!trimmed || trimmed === "*") return null;
  const parsed = parseLocaleTag(trimmed);
  if (!parsed) return null;
  if (parsed.baseLower === "zh" && state.blockBareZh) return null;

  const exact =
    compiled.byLower.get(parsed.rawLower) ||
    compiled.byLower.get(parsed.normalizedLower) ||
    compiled.byLower.get(parsed.baseLower);
  if (exact) return exact;

  const { lang, region, maxScript, baseLower } = parsed;

  if (lang === "zh") {
    if (region) {
      const regionLower = region.toLowerCase();
      const byRegion = compiled.list.find(
        (e) =>
          e.parsed &&
          e.parsed.lang === "zh" &&
          e.parsed.region === region &&
          e.parsed.maxScript === maxScript &&
          e.parsed.baseLower === `zh${e.parsed.script ? `-${e.parsed.script}` : ""}-${regionLower}`
      );
      if (byRegion) return byRegion.tag;
    }
    if (maxScript === "hans") {
      return compiled.byLower.get("zh") || compiled.byLower.get("zh-hans") || null;
    }
    const byScript = compiled.list.find(
      (e) =>
        e.parsed &&
        e.parsed.lang === "zh" &&
        e.parsed.script === maxScript &&
        !e.parsed.region &&
        e.parsed.baseLower === `zh-${maxScript}`
    );
    if (byScript) return byScript.tag;
    state.blockBareZh = true;
    return null;
  }

  if (region) {
    const regionLower = region.toLowerCase();
    const byRegion = compiled.list.find(
      (e) =>
        e.parsed &&
        e.parsed.lang === lang &&
        e.parsed.region === region &&
        e.parsed.maxScript === maxScript &&
        e.parsed.baseLower === `${lang}${e.parsed.script ? `-${e.parsed.script}` : ""}-${regionLower}`
    );
    if (byRegion) return byRegion.tag;
  }

  if (lang === "es" && maxScript === "latn" && region && ES_419_REGIONS.has(region)) {
    const latam = compiled.byLower.get("es-419");
    if (latam) return latam;
  }

  if (parsed.script) {
    const byScript = compiled.list.find(
      (e) =>
        e.parsed &&
        e.parsed.lang === lang &&
        e.parsed.script === parsed.script &&
        !e.parsed.region &&
        e.parsed.baseLower === `${lang}-${parsed.script}`
    );
    if (byScript) return byScript.tag;
  }

  const byLang = compiled.list.find(
    (e) =>
      e.parsed &&
      e.parsed.lang === lang &&
      !e.parsed.script &&
      !e.parsed.region &&
      e.parsed.baseLower === lang &&
      e.parsed.maxScript === maxScript
  );
  if (byLang) return byLang.tag;

  const sibling = SIBLING_LOCALES[baseLower];
  if (sibling) {
    const target = compiled.byLower.get(sibling);
    if (target) return target;
  }

  // Brazilian Portuguese is the only Portuguese we write, so every Latin-script
  // Portuguese preference reads it unless a closer catalog is packaged.
  if (lang === "pt" && maxScript === "latn") {
    const brazilian = compiled.byLower.get("pt-br");
    if (brazilian) return brazilian;
  }

  if (lang === "en" && maxScript === "latn") {
    const enUs = compiled.byLower.get("en-us");
    if (enUs) return enUs;
  }

  return null;
}

export function negotiateAcceptLanguage(header, packaged = Object.keys(LOCALES), options = {}) {
  const fallback =
    options && options.fallback !== undefined ? options.fallback : DEFAULT_LOCALE_FALLBACK;
  if (typeof header !== "string") return fallback;
  if (
    packaged == null ||
    typeof packaged === "string" ||
    typeof packaged[Symbol.iterator] !== "function"
  ) {
    return fallback;
  }
  const compiled = compilePackagedLocales(packaged);
  if (compiled.list.length === 0) return fallback;
  const preferences = parseAcceptLanguageHeader(header);
  const state = { blockBareZh: false };
  for (const pref of preferences) {
    const matched = matchSingleLocale(pref.tag, compiled, state);
    if (matched !== null) return matched;
  }
  return fallback;
}
