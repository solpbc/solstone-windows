// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Import handoff, version 2 of the journal web host contract. The journal's
//! import page asks the app to pick files; the app holds them in its own queue
//! and reports their progress. The page never receives a path, the bytes or the
//! pairing credential.

use std::sync::OnceLock;

use serde_json::{json, Map, Value};

use crate::auth_host::{self, AuthContract, AuthMessage};
use crate::export_host::{self, ExportContract, ExportMessage};
use crate::tile_host::{self, TileContract, TileOpen};
use crate::{HostContractError, JournalOrigin};

/// The constants the journal publishes for this contract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportContract {
    pub version: u64,
    pub capability: String,
    pub pick: String,
    pub reply: String,
    pub status: String,
    pub event: String,
    pub drop: String,
    pub unsupported: String,
    pub context_max_bytes: usize,
}

/// The address on the journal's own origin the page asks the app through. The
/// app answers it before the request leaves the window, so it never reaches
/// the journal, and it is not a Tauri page call.
pub const HOST_PATH: &str = "/_solstone/import-host";
/// The request header carrying the page's message: its JSON, percent-encoded.
pub const HOST_HEADER: &str = "x-solstone-host";
/// The response header carrying the app's answer: its JSON, form-encoded.
pub const REPLY_HEADER: &str = "x-solstone-reply";

pub fn bundled_import_contract() -> &'static [u8] {
    include_bytes!("../../../contracts/journal-web-host/import-host-contract.json")
}

pub fn import_contract(bytes: &[u8]) -> Result<ImportContract, HostContractError> {
    let value: Value = serde_json::from_slice(bytes).map_err(|_| HostContractError::Malformed)?;
    let text = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
            .map(str::to_owned)
            .ok_or(HostContractError::Malformed)
    };
    let version = value
        .get("version")
        .and_then(Value::as_u64)
        .ok_or(HostContractError::Malformed)?;
    if version != 2 {
        return Err(HostContractError::Unsupported);
    }
    Ok(ImportContract {
        version,
        capability: text("capability")?,
        pick: text("pick")?,
        reply: text("reply")?,
        status: text("status")?,
        event: text("event")?,
        drop: text("drop")?,
        unsupported: text("unsupported")?,
        context_max_bytes: value
            .get("contextMaxBytes")
            .and_then(Value::as_u64)
            .and_then(|v| usize::try_from(v).ok())
            .ok_or(HostContractError::Malformed)?,
    })
}

/// The adapter installed in every journal document. It acts only in the top
/// document on the paired origin: WebView2 runs initialization scripts in
/// frames too, whatever the main-frame-only option says.
const PAGE_ADAPTER: &str = r#"((contract, auth, exportContract, tileContract, origin, nonce, path, ask, answer, tilesNonce, words, frame) => {
  if (window !== window.top || location.origin !== origin) return;
  if (window[contract.capability] !== undefined) return;
  const fetch = window.fetch.bind(window);
  const encode = text => encodeURIComponent(text);
  const decode = text => decodeURIComponent(text.replace(/\+/g, ' '));
  const post = async message => {
    const response = await fetch(path, {method:'POST', cache:'no-store', credentials:'same-origin',
      headers:{[ask]: encode(JSON.stringify({nonce, message}))}});
    const reply = response.headers.get(answer);
    if (!response.ok || !reply) throw new Error('host unavailable');
    return JSON.parse(decode(reply));
  };
  const authTypes = auth && auth.version === contract.version && auth.capability === contract.capability
    ? [auth.prepare, auth.authorize, auth.cancel]
    : [];
  const exportTypes = exportContract && exportContract.version === contract.version && exportContract.capability === contract.capability
    ? [exportContract.start, exportContract.status, exportContract.pause, exportContract.resume, exportContract.cancel, exportContract.reveal, exportContract.deviceSpace]
    : [];
  // Tile opening is advertised only while the paired journal has tiles on.
  // Each document queries initial state without holding up its load and accepts
  // live monotonic updates pushed from the host on its dedicated event channel.
  const tileTypes = tileContract && tileContract.version === contract.version && tileContract.capability === contract.capability
    ? [tileContract.open]
    : [];
  let tilesOn = false;
  let tilesVersion = 0;
  if (tileTypes.length) {
    if (typeof tilesNonce === 'string' && tilesNonce.length) {
      window.addEventListener('solstone-tiles-' + tilesNonce, event => {
        const detail = event?.detail;
        if (!detail || detail.nonce !== tilesNonce || typeof detail.version !== 'number') return;
        if (detail.version > tilesVersion) {
          tilesVersion = detail.version;
          tilesOn = detail.on === true;
        }
      });
    }
    post({type:'host.tiles'}).then(reply => {
      const version = typeof reply?.version === 'number' ? reply.version : 0;
      if (version >= tilesVersion) {
        tilesVersion = version;
        tilesOn = reply?.on === true;
      }
    }).catch(() => {});
  }
  const lockTypes = ['dashboardLock.policy', 'dashboardLock.openSettings', 'dashboardLock.lock'];
  const documentId = crypto.randomUUID();
  // A document obtains its navigation generation once. A queued request from
  // a departed document cannot apply its interval to the next one.
  let epoch;
  const postLock = async message => {
    epoch ??= post({type:'host.dashboard.epoch'});
    return post({...message, documentId, epoch:(await epoch).epoch});
  };
  Object.defineProperty(window, '__solstoneDashboardDocument', {value:documentId});
  Object.defineProperty(window, '__solstoneDashboardUsePin', {value: async (expected, supported = true) => {
    if (expected !== documentId || window.solDashboardLock?.deviceUnlockVersion !== 1) return;
    await window.solDashboardLock.deviceScreenLocked();
    await window.solDashboardLock.deviceState({version:1,supported:Boolean(supported),enabled:false,unlocked:false});
    await postLock({type:'host.dashboard.pinReady', version:1, id:crypto.randomUUID()});
  }});
  // A real lock of this page (not a cover) closes any open tile window.
  if (tileTypes.length)
    window.addEventListener('sol-dashboard-lock-engaged', () => {
      postLock({type:'host.tile.lockEngaged', version:1, id:crypto.randomUUID()}).catch(() => {});
    });
  const continuityTypes = words ? [words.ready, words.settled, words.wake] : [];
  let state = Object.freeze({version:words?.messageVersion, session:documentId,
    sequence:0, visibility:'visible', availability:'unknown'});
  const apply = next => {
    if (next?.session !== documentId || next.sequence <= state.sequence || state.visibility === 'retired') return;
    // A screen lock can happen while the renderer is dead. Invalidate the
    // grant here, before the replacement can answer for this showing.
    if (next.screenLocked && next.visibility === 'visible') {
      if (!window.solDashboardLock?.deviceScreenLocked) throw new Error('missing dashboard lock');
      window.solDashboardLock.deviceScreenLocked();
    }
    state = Object.freeze(next);
    if (state.visibility !== 'visible') {
      clearTimeout(timer); timer = undefined;
      clearTimeout(exportTimer); exportTimer = undefined;
    } else {
      if (items.size && !updating && !timer && state.visibility === 'visible') timer = setTimeout(update, 0);
      if (activeExportId && !exporting && !exportTimer) exportTimer = setTimeout(pollExport, 0);
    }
    window.dispatchEvent(new CustomEvent(words.event, {detail:state}));
  };
  Object.defineProperty(window, '__solstoneContinuity', {value:apply});
  // The window around the page: the room its buttons take, and a view asked
  // for by number. The app sets the room again at the start of each document.
  const windowTypes = [frame.menu, frame.escape];
  let room;
  let pageKnowsWindow = false;
  Object.defineProperty(window, '__solstoneWindow', {value: detail => {
    if ('strip' in detail) room = Object.freeze(detail);
    window.dispatchEvent(new CustomEvent(frame.event, {detail}));
  }});
  // Escape belongs to the page first. A page that never asked for the window
  // can't say when it had no use for the key: it had none if the press changed
  // nothing while the page handled it. The browser closes its own dialogs
  // afterwards, and a field keeps the key.
  let watching = null, changed = false;
  // Hiding what is hidden already changes nothing.
  const note = records => {
    changed ||= records.some(one => one.type !== 'attributes' ||
      one.oldValue !== one.target.getAttributeNS(one.attributeNamespace, one.attributeName));
  };
  const watched = () => {
    window.removeEventListener('keydown', escapeEnds);
    if (watching) note(watching.takeRecords());
    watching?.disconnect();
    watching = null;
  };
  function escapeEnds(event) {
    watched();
    if (event.key === 'Escape' && !event.defaultPrevented && !changed)
      postLock({type:frame.escape, version:1, id:crypto.randomUUID()}).catch(() => {});
  }
  window.addEventListener('keydown', event => {
    watched();
    if (pageKnowsWindow || event.key !== 'Escape' || event.repeat || event.isComposing || document.fullscreenElement ||
        document.querySelector('dialog[open], :popover-open, body.has-managed-dialog') ||
        event.target?.closest?.('input, textarea, select, [contenteditable]')) return;
    changed = false;
    watching = new MutationObserver(note);
    watching.observe(document, {subtree:true, childList:true, attributes:true, attributeOldValue:true, characterData:true});
    // Added during the press, so it comes after the page's own listeners.
    window.addEventListener('keydown', escapeEnds);
  }, true);
  // The window has no way back, forward or to a reload.
  for (const type of ['mousedown', 'mouseup', 'auxclick'])
    window.addEventListener(type, event => { if (event.button === 3 || event.button === 4) event.preventDefault(); }, true);
  const allTypes = Object.freeze([contract.pick, ...continuityTypes, ...authTypes, ...exportTypes, ...lockTypes, ...windowTypes]);
  const withTiles = Object.freeze([...allTypes, ...tileTypes]);
  const items = new Map();
  let timer, updating = false, exporting = false;
  let exportTimer;
  let activeExportId = null;
  let lastExportSerial = null;
  function emitExport(reply) {
    if (!exportContract || !reply || typeof reply.phase !== 'string') return;
    const serial = JSON.stringify({
      export_id: reply.export_id ?? null, phase: reply.phase,
      bytes_written: reply.bytes_written ?? 0, total_bytes: reply.total_bytes ?? 0,
      destination_display: reply.destination_display ?? null,
      pause_reason: reply.pause_reason ?? null, error_code: reply.error_code ?? null,
      can_reveal: Boolean(reply.can_reveal), verified: Boolean(reply.verified),
    });
    if (serial !== lastExportSerial) {
      lastExportSerial = serial;
      window.dispatchEvent(new CustomEvent(exportContract.event, {detail:{
        ...reply, type:exportContract.status,
      }}));
    }
    if (reply.phase === 'transferring' || reply.phase === 'verifying' || reply.phase === 'paused') {
      activeExportId = reply.export_id || activeExportId;
      if (state.visibility === 'visible' && !exportTimer) exportTimer = setTimeout(pollExport, reply.phase === 'paused' ? 1000 : 250);
    } else {
      activeExportId = null;
      if (exportTimer) { clearTimeout(exportTimer); exportTimer = undefined; }
    }
  }
  async function pollExport() {
    exportTimer = undefined;
    if (state.visibility !== 'visible' || !exportContract || !activeExportId) return;
    if (exporting) return;
    exporting = true;
    try {
      const reply = await post({type:exportContract.status, id:crypto.randomUUID(), export_id:activeExportId});
      emitExport(reply);
    } catch (_) {
      if (state.visibility === 'visible') exportTimer = setTimeout(pollExport, 500);
    } finally { exporting = false; }
  }
  async function update() {
    timer = undefined;
    if (state.visibility !== 'visible' || updating) return;
    updating = true;
    let allReview = true;
    for (const [item, record] of items) {
      if (state.visibility !== 'visible') break;
      try {
        const status = await post({type:'host.status', id:record.id, item});
        if (state.visibility !== 'visible') break;
        const serial = JSON.stringify(status);
        if (record.last !== serial) {
          record.last = serial;
          window.dispatchEvent(new CustomEvent(contract.event, {detail:{
            ...status, type:contract.status, item, name:record.name, id:record.id,
          }}));
        }
        const awaitingReview = status.state === 'attention' && status.review_required === true;
        if (status.state === 'delivered' || status.state === 'gone' ||
            (status.state === 'attention' && !awaitingReview)) {
          items.delete(item);
        } else if (!awaitingReview) {
          allReview = false;
        }
      } catch (_) { allReview = false; /* Read the status again while the document is open. */ }
    }
    updating = false;
    timer = items.size && state.visibility === 'visible' ? setTimeout(update, allReview ? 2000 : 400) : undefined;
  }
  Object.defineProperty(window, contract.capability, {value:Object.freeze({
    version:contract.version,
    get continuity() { return state; },
    get [frame.property]() { pageKnowsWindow = true; return room; },
    get types() { return tilesOn ? withTiles : allTypes; },
    async send(message) {
      if (!message || typeof message.id !== 'string' || typeof message.type !== 'string') throw new TypeError();
      if (continuityTypes.includes(message.type)) {
        const result = await postLock(message);
        if (result?.grant) {
          const url = new URL(result.grant);
          if (url.origin !== origin || url.pathname !== '/_bridge/bootstrap') return {restored:false};
          try {
            const response = await fetch(url.href, {credentials:'same-origin', mode:'same-origin',
              cache:'no-store', referrerPolicy:'no-referrer', signal:AbortSignal.timeout(4000)});
            return {restored:response.redirected && response.ok && response.url === origin + '/_solstone/authorized'};
          } catch (_) { return {restored:false}; }
        }
        apply(result);
        return result;
      }
      if (lockTypes.includes(message.type) || windowTypes.includes(message.type)) return await postLock(message);
      if (authTypes.includes(message.type)) return await post(message);
      if (tileTypes.includes(message.type))
        return tilesOn ? await post(message) : {type:contract.unsupported, id:message.id};
      if (exportTypes.includes(message.type)) {
        const reply = await post(message);
        if (message.type !== exportContract.reveal && message.type !== exportContract.deviceSpace) emitExport(reply);
        return reply;
      }
      if (message.type !== contract.pick) return {type:contract.unsupported, id:message.id};
      const reply = await post(message);
      for (const item of reply.items || []) items.set(item.item, {id:message.id, name:item.name});
      if (items.size && !updating && !timer && state.visibility === 'visible') timer = setTimeout(update, 0);
      return reply;
    }
  })});
  window.addEventListener(contract.drop, event => {
    // A card can take a drop with its own choices. A drop elsewhere is a quick import.
    queueMicrotask(() => {
      if (!event.defaultPrevented && event.detail?.token)
        window[contract.capability].send({type:contract.pick, id:crypto.randomUUID(), area:'quick',
          accept:[], multiple:true, context:{}, drop:event.detail.token}).catch(() => {});
    });
  });
  // A local recovery document never runs the dashboard. An older shell
  // has the device lock but no continuity host. Clear any prior grant
  // before a cold return to that shell.
  window.addEventListener('load', async () => {
    const local = (location.pathname === '/_solstone/offline' && !!document.querySelector('a.retry')) ||
      (location.pathname === '/_solstone/social-join' && !!document.getElementById('solstone-social-join'));
    const legacy = !window.solDashboardHost && window.solDashboardLock?.deviceUnlockVersion === 1;
    if (!local && !legacy) return;
    if (legacy) {
      epoch ??= post({type:'host.dashboard.epoch'});
      const context = await epoch.catch(() => null);
      if (!context?.recovering) return;
      window.solDashboardLock.deviceScreenLocked();
    }
    postLock({type:'host.dashboard.cold', local, version:1, id:crypto.randomUUID()}).catch(() => {});
  }, {once:true});
  document.addEventListener('DOMContentLoaded', () => {
    if (location.pathname === '/_solstone/social-join') {
      const root = document.getElementById('solstone-social-join');
      const dataEl = document.getElementById('social-join-copy');
      if (!root || !dataEl) return;
      let copy;
      try { copy = JSON.parse(dataEl.textContent || '{}'); } catch (_) { return; }
      const titleEl = document.getElementById('social-join-title');
      const bodyEl = document.getElementById('social-join-body');
      const actionsEl = document.getElementById('social-join-actions');
      const statusEl = document.getElementById('social-join-status');
      const retryBtn = root.querySelector('[data-action="retry"]');
      const openBtn = root.querySelector('[data-action="open"]');
      const discardBtn = root.querySelector('[data-action="discard"]');
      if (!titleEl || !bodyEl || !actionsEl || !statusEl || !retryBtn || !openBtn || !discardBtn) return;
      const applyState = state => {
        if (root.dataset.state === state) return;
        root.dataset.state = state;
        const notReady = state === 'not_ready';
        const nextTitle = notReady ? copy.not_ready_title : copy.needs_update_title;
        const nextBody = notReady ? copy.not_ready_body : copy.needs_update_body;
        document.title = nextTitle;
        titleEl.textContent = nextTitle;
        bodyEl.textContent = nextBody;
        retryBtn.className = notReady ? 'btn btn-secondary' : 'btn btn-primary';
        openBtn.className = notReady ? 'btn btn-primary' : 'btn btn-secondary';
        actionsEl.replaceChildren(notReady ? openBtn : retryBtn, notReady ? retryBtn : openBtn);
      };
      let busy = false;
      retryBtn.addEventListener('click', async () => {
        if (busy) return;
        busy = true;
        retryBtn.disabled = true;
        retryBtn.textContent = copy.checking;
        statusEl.textContent = copy.checking;
        try {
          const reply = await post({type: 'host.social_join.retry'});
          if (reply && reply.outcome === 'supported') return;
          if (reply && reply.outcome === 'missing') {
            location.replace('/');
            return;
          }
          if (reply && reply.outcome === 'needs_update') {
            applyState('needs_update');
            statusEl.textContent = copy.still_needs_update;
          } else if (reply && reply.outcome === 'not_ready') {
            applyState('not_ready');
            statusEl.textContent = copy.still_not_ready;
          } else {
            statusEl.textContent = copy.unreachable;
          }
        } catch (_) {
          statusEl.textContent = copy.unreachable;
        }
        retryBtn.textContent = copy.try_again;
        retryBtn.disabled = false;
        busy = false;
      });
      discardBtn.addEventListener('click', async () => {
        if (busy) return;
        busy = true;
        retryBtn.disabled = true;
        discardBtn.disabled = true;
        try {
          const reply = await post({type: 'host.social_join.discard'});
          if (reply && reply.outcome === 'discarded') {
            location.replace('/');
            return;
          }
        } catch (_) {}
        retryBtn.disabled = false;
        discardBtn.disabled = false;
        busy = false;
      });
      return;
    }
    if (location.pathname !== '/_solstone/offline' &&
        document.contentType === 'text/plain' &&
        (document.body?.textContent || '').trim() === 'journal unreachable') {
      location.replace('/_solstone/offline?next=' + encodeURIComponent(location.pathname + location.search + location.hash));
      return;
    }
    if (window.solstoneImportContract?.version === contract.version)
      post({type:'host.ready'}).catch(() => {});
  }, {once:true});
})"#;

/// The page adapter, bound to one window's origin and secret.
pub fn page_script(contract: &[u8], origin: &JournalOrigin, nonce: &str) -> String {
    page_script_with_contracts(
        contract,
        Some(auth_host::bundled_auth_contract()),
        Some(export_host::bundled_export_contract()),
        origin,
        nonce,
    )
}

/// The page adapter, bound to one window's origin, secret, and optional OAuth
/// brokerage contract.
pub fn page_script_with_auth(
    contract: &[u8],
    auth_contract: Option<&[u8]>,
    origin: &JournalOrigin,
    nonce: &str,
) -> String {
    page_script_with_contracts(
        contract,
        auth_contract,
        Some(export_host::bundled_export_contract()),
        origin,
        nonce,
    )
}

/// The page adapter, bound to one window's origin, secret, optional OAuth
/// brokerage contract, and optional export host contract.
pub fn page_script_with_contracts(
    contract: &[u8],
    auth_contract: Option<&[u8]>,
    export_contract: Option<&[u8]>,
    origin: &JournalOrigin,
    nonce: &str,
) -> String {
    page_script_with_tiles(
        contract,
        auth_contract,
        export_contract,
        None,
        origin,
        nonce,
        None,
    )
}

/// The page adapter with every optional contract. `tile_contract` is `Some`
/// whenever the window supports tiles: the page starts dark, asks `host.tiles`
/// for initial state, and receives live monotonic pushes keyed by `tiles_nonce`
/// (kept separate from the master bridge `nonce`).
pub fn page_script_with_tiles(
    contract: &[u8],
    auth_contract: Option<&[u8]>,
    export_contract: Option<&[u8]>,
    tile_contract: Option<&[u8]>,
    origin: &JournalOrigin,
    nonce: &str,
    tiles_nonce: Option<&str>,
) -> String {
    let contract: Value = serde_json::from_slice(contract).unwrap_or(Value::Null);
    let auth: Value = auth_contract
        .and_then(|bytes| serde_json::from_slice(bytes).ok())
        .unwrap_or(Value::Null);
    let export: Value = export_contract
        .and_then(|bytes| serde_json::from_slice(bytes).ok())
        .unwrap_or(Value::Null);
    let tiles: Value = tile_contract
        .and_then(|bytes| serde_json::from_slice(bytes).ok())
        .unwrap_or(Value::Null);
    let tiles_nonce_value: Value = tiles_nonce.map(Value::from).unwrap_or(Value::Null);
    format!(
        "{PAGE_ADAPTER}({contract}, {auth}, {export}, {tiles}, {}, {}, {}, {}, {}, {tiles_nonce_value}, {}, {});",
        Value::from(origin.ascii()),
        Value::from(nonce),
        Value::from(HOST_PATH),
        Value::from(HOST_HEADER),
        Value::from(REPLY_HEADER),
        crate::continuity::CONTRACT,
        crate::window_host::CONTRACT
    )
}

/// Push one monotonic tile-availability update into the journal window's top
/// document on `origin`. Uses the window's dedicated `tiles_nonce`, never the
/// master bridge `nonce`.
pub fn tiles_availability_script(
    tiles_nonce: &str,
    origin: &JournalOrigin,
    on: bool,
    version: u64,
) -> String {
    format!(
        "(() => {{ if (window !== window.top || location.origin !== {}) return; window.dispatchEvent(new CustomEvent({}, {{detail:{{nonce:{}, on:{}, version:{version}}}}})); }})();",
        Value::from(origin.ascii()),
        Value::from(format!("solstone-tiles-{tiles_nonce}")),
        Value::from(tiles_nonce),
        if on { "true" } else { "false" },
    )
}

/// The full address the app answers for this window.
pub fn endpoint(origin: &JournalOrigin) -> String {
    format!("{}{HOST_PATH}", origin.ascii())
}

/// The event the app raises in the page for a file dropped on the window.
pub fn drop_script(contract: &ImportContract, token: &str) -> String {
    format!(
        "window.dispatchEvent(new CustomEvent({}, {{cancelable:true, detail:{{token:{}}}}}));",
        Value::from(contract.drop.as_str()),
        Value::from(token)
    )
}

/// A file pick the page asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub id: String,
    pub area: String,
    pub accept: Vec<String>,
    pub multiple: bool,
    pub context: Map<String, Value>,
    pub drop: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    DashboardEpoch,
    Continuity {
        epoch: u64,
        document: String,
        message: Value,
    },
    Dashboard {
        epoch: u64,
        document: String,
        action: DashboardAction,
    },
    /// About the window around the page (`window.*`), from the document that
    /// carries this navigation epoch.
    Window {
        epoch: u64,
        message: crate::window_host::Message,
    },
    /// The page carries the v2 contract, so a drop can go to it.
    Ready,
    /// Where one held item stands. `None` is an item this app never issued.
    Status(Option<String>),
    Pick(Pick),
    /// An OAuth brokerage message (`auth.prepare`, `auth.authorize`, `auth.cancel`).
    Auth(AuthMessage),
    /// A journal export host message (`export.*`).
    Export(ExportMessage),
    /// An export message whose fields failed validation.
    ExportInvalid(String),
    /// Re-probe the paired journal for a held social space invite.
    SocialJoinRetry,
    /// Discard any held social space invite from this device.
    SocialJoinDiscard,
    /// Open one tile in its own window (`tile.open`).
    TileOpen(TileOpen),
    /// Whether this window may offer `tile.open` now (`host.tiles`).
    Tiles,
    /// A pick this app cannot act on as asked.
    Refused(String),
    Unsupported(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum DashboardAction {
    Cold {
        local: bool,
    },
    Policy {
        pin: bool,
        seconds: u64,
    },
    OpenSettings,
    PinReady,
    Lock,
    /// The page really locked (lock now, its deadline, or another tab's lock),
    /// as opposed to a cover: close any open tile.
    LockEngaged,
}

const MAX_MESSAGE_BYTES: usize = 65_536;

fn token(value: &str, max: usize, allowed: impl Fn(char) -> bool) -> bool {
    !value.is_empty() && value.len() <= max && value.chars().all(allowed)
}

fn default_auth_contract() -> Option<&'static AuthContract> {
    static BUNDLED: OnceLock<Option<AuthContract>> = OnceLock::new();
    BUNDLED
        .get_or_init(|| auth_host::auth_contract(auth_host::bundled_auth_contract()).ok())
        .as_ref()
}

fn default_export_contract() -> Option<&'static ExportContract> {
    static BUNDLED: OnceLock<Option<ExportContract>> = OnceLock::new();
    BUNDLED
        .get_or_init(|| export_host::export_contract(export_host::bundled_export_contract()).ok())
        .as_ref()
}

/// Check one request header from the page. `None` did not come from this
/// window's adapter, and gets no answer but a refusal.
pub fn parse(contract: &ImportContract, header: &str, nonce: &str) -> Option<Request> {
    parse_with_contracts(
        contract,
        default_auth_contract(),
        default_export_contract(),
        header,
        nonce,
    )
}

/// Check one request header from the page against the import contract and
/// optional OAuth brokerage contract.
pub fn parse_with_auth(
    contract: &ImportContract,
    auth: Option<&AuthContract>,
    header: &str,
    nonce: &str,
) -> Option<Request> {
    parse_with_contracts(contract, auth, default_export_contract(), header, nonce)
}

/// Check one request header from the page against the import, OAuth brokerage,
/// and journal export host contracts.
pub fn parse_with_contracts(
    contract: &ImportContract,
    auth: Option<&AuthContract>,
    export: Option<&ExportContract>,
    header: &str,
    nonce: &str,
) -> Option<Request> {
    parse_with_tiles(contract, auth, export, None, header, nonce)
}

/// Check one request header from the page against every host contract. A
/// `tile.open` is a request only when `tiles` is `Some`, the same condition
/// under which the adapter advertised it.
pub fn parse_with_tiles(
    contract: &ImportContract,
    auth: Option<&AuthContract>,
    export: Option<&ExportContract>,
    tiles: Option<&TileContract>,
    header: &str,
    nonce: &str,
) -> Option<Request> {
    if header.len() > MAX_MESSAGE_BYTES * 2 {
        return None;
    }
    let text = decode(header.trim())?;
    if text.len() > MAX_MESSAGE_BYTES {
        return None;
    }
    let value: Value = serde_json::from_str(&text).ok()?;
    if value.get("nonce")?.as_str()? != nonce {
        return None;
    }
    let message = value.get("message")?.as_object()?;
    let kind = message.get("type").and_then(Value::as_str).unwrap_or("");
    let id = message
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty() && id.len() <= 128)
        .map(str::to_owned);
    if let Some(export_contract) = export {
        if let Some(req_id) = id.clone() {
            if let Some(parsed) = export_host::parse_message(export_contract, kind, req_id, message)
            {
                return Some(match parsed {
                    Ok(msg) => Request::Export(msg),
                    Err(bad_id) => Request::ExportInvalid(bad_id),
                });
            }
        } else if kind == export_contract.start
            || kind == export_contract.status
            || kind == export_contract.pause
            || kind == export_contract.resume
            || kind == export_contract.cancel
            || kind == export_contract.reveal
            || kind == export_contract.device_space
        {
            return Some(Request::Unsupported(String::new()));
        }
    }
    let request = match kind {
        "host.dashboard.epoch" => Request::DashboardEpoch,
        "continuity.ready"
        | "continuity.settled"
        | "continuity.wake"
        | "dashboardLock.policy"
        | "dashboardLock.openSettings"
        | "dashboardLock.lock"
        | "host.dashboard.cold"
        | "host.dashboard.pinReady"
        | "host.tile.lockEngaged" => {
            if id.is_none() || message.get("version")?.as_u64()? != 1 {
                return None;
            }
            let document = message.get("documentId")?.as_str()?;
            if document.len() != 36 || !document.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')
            {
                return None;
            }
            if kind.starts_with("continuity.") {
                return Some(Request::Continuity {
                    epoch: message.get("epoch")?.as_u64()?,
                    document: document.to_owned(),
                    message: Value::Object(message.clone()),
                });
            }
            let action = match kind {
                "dashboardLock.policy" => {
                    let pin = message.get("pinEnabled")?.as_bool()?;
                    let seconds = message.get("timeoutSeconds")?.as_u64()?;
                    if !matches!(seconds, 0 | 60 | 300 | 900) || (!pin && seconds != 300) {
                        return None;
                    }
                    DashboardAction::Policy { pin, seconds }
                }
                "dashboardLock.lock" => DashboardAction::Lock,
                "host.dashboard.cold" => DashboardAction::Cold {
                    local: message.get("local")?.as_bool()?,
                },
                "host.dashboard.pinReady" => DashboardAction::PinReady,
                "host.tile.lockEngaged" => DashboardAction::LockEngaged,
                _ => DashboardAction::OpenSettings,
            };
            Request::Dashboard {
                epoch: message.get("epoch")?.as_u64()?,
                document: document.to_owned(),
                action,
            }
        }
        kind if kind.starts_with("window.") => {
            let id = id?;
            if message.get("version")?.as_u64()? != 1 {
                return None;
            }
            match crate::window_host::parse(kind, message) {
                Some(parsed) => Request::Window {
                    epoch: message.get("epoch")?.as_u64()?,
                    message: parsed,
                },
                None => Request::Unsupported(id),
            }
        }
        "host.ready" => Request::Ready,
        "host.social_join.retry" => Request::SocialJoinRetry,
        "host.social_join.discard" => Request::SocialJoinDiscard,
        "host.status" => Request::Status(
            message
                .get("item")
                .and_then(Value::as_str)
                .filter(|item| {
                    item.len() == 64
                        && token(item, 64, |c| c.is_ascii_digit() || ('a'..='f').contains(&c))
                })
                .map(str::to_owned),
        ),
        kind if kind == contract.pick => match id {
            None => Request::Unsupported(String::new()),
            Some(id) => pick(contract, id, message),
        },
        "host.tiles" if tiles.is_some() => Request::Tiles,
        kind if tiles.is_some_and(|t| kind == t.open) => match id {
            None => Request::Unsupported(String::new()),
            Some(id) => Request::TileOpen(tile_host::parse_open(id, message)),
        },
        kind if auth.is_some_and(|a| kind == a.prepare) => match id {
            None => Request::Unsupported(String::new()),
            Some(id) => Request::Auth(AuthMessage::Prepare {
                id,
                raw: message.clone(),
            }),
        },
        kind if auth.is_some_and(|a| kind == a.authorize) => match id {
            None => Request::Unsupported(String::new()),
            Some(id) => Request::Auth(AuthMessage::Authorize {
                id,
                raw: message.clone(),
            }),
        },
        kind if auth.is_some_and(|a| kind == a.cancel) => match id {
            None => Request::Unsupported(String::new()),
            Some(id) => Request::Auth(AuthMessage::Cancel {
                id,
                raw: message.clone(),
            }),
        },
        _ => Request::Unsupported(id.unwrap_or_default()),
    };
    Some(request)
}

fn pick(contract: &ImportContract, id: String, message: &Map<String, Value>) -> Request {
    let area = message.get("area").and_then(Value::as_str).filter(|area| {
        token(area, 96, |c| {
            c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')
        })
    });
    let context = message
        .get("context")
        .and_then(Value::as_object)
        .filter(|context| {
            serde_json::to_string(context)
                .is_ok_and(|text| text.len() <= contract.context_max_bytes)
        });
    let multiple = message.get("multiple").and_then(Value::as_bool);
    let accept = message.get("accept").and_then(Value::as_array);
    let drop = match message.get("drop") {
        None => Some(None),
        Some(Value::String(token)) if !token.is_empty() && token.len() <= 128 => {
            Some(Some(token.clone()))
        }
        Some(_) => None,
    };
    match (area, context, multiple, accept, drop) {
        (Some(area), Some(context), Some(multiple), Some(accept), Some(drop)) => {
            Request::Pick(Pick {
                id,
                area: area.to_owned(),
                accept: accept
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
                multiple,
                context: context.clone(),
                drop,
            })
        }
        _ => Request::Refused(id),
    }
}

/// The picker's first view: the extensions the page asked for, as a Windows
/// filter name and pattern. Media types have no Windows pattern and are left
/// out. The owner can always switch to every file.
pub fn picker_filter(accept: &[String]) -> Option<(String, String)> {
    let patterns: Vec<String> = accept
        .iter()
        .filter_map(|entry| entry.strip_prefix('.'))
        .filter(|ext| {
            token(ext, 32, |c| {
                c.is_ascii_alphanumeric() || c == '_' || c == '-'
            })
        })
        .take(64)
        .map(|ext| format!("*.{}", ext.to_ascii_lowercase()))
        .collect();
    if patterns.is_empty() {
        return None;
    }
    Some((patterns.join(", "), patterns.join(";")))
}

/// What the app tells the page about a pick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Queued,
    Refused,
    Busy,
    Cancelled,
}

impl Outcome {
    fn token(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Refused => "refused",
            Self::Busy => "busy",
            Self::Cancelled => "cancelled",
        }
    }
}

/// One held file in a reply: the queue's id and the original display name.
pub struct Accepted {
    pub item: String,
    pub name: String,
}

pub struct Declined {
    pub name: String,
    pub reason: String,
}

pub fn pick_reply(
    contract: &ImportContract,
    id: &str,
    outcome: Outcome,
    accepted: &[Accepted],
    declined: &[Declined],
    reason: Option<&str>,
) -> Value {
    let mut reply = json!({"type": contract.reply, "id": id, "outcome": outcome.token()});
    if !accepted.is_empty() {
        reply["items"] = accepted
            .iter()
            .map(|a| json!({"item": a.item, "name": a.name}))
            .collect();
    }
    if !declined.is_empty() {
        reply["refused"] = declined
            .iter()
            .map(|d| json!({"name": d.name, "reason": d.reason}))
            .collect();
    }
    if let Some(reason) = reason {
        reply["reason"] = reason.into();
    }
    reply
}

pub fn unsupported_reply(contract: &ImportContract, id: &str) -> Value {
    json!({"type": contract.unsupported, "id": id})
}

/// The answer header the app sends back to the request that asked.
pub fn reply_header(reply: &Value) -> String {
    url::form_urlencoded::byte_serialize(reply.to_string().as_bytes()).collect()
}

/// Percent-decode the page's header. A malformed escape or invalid UTF-8 is
/// not from the adapter.
fn decode(header: &str) -> Option<String> {
    let bytes = header.as_bytes();
    if !bytes.iter().all(|b| b.is_ascii_graphic()) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    fn contract() -> ImportContract {
        import_contract(bundled_import_contract()).expect("bundled contract")
    }

    // What the adapter sends: encodeURIComponent of the JSON.
    fn header(value: Value) -> String {
        value
            .to_string()
            .bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
                    (b as char).to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect()
    }

    fn envelope(message: Value) -> String {
        header(json!({"nonce": "secret", "message": message}))
    }

    fn request(message: Value) -> Request {
        parse(&contract(), &envelope(message), "secret").expect("answered")
    }

    #[test]
    fn dashboard_policy_is_versioned_and_never_accepts_admission_from_the_page() {
        let c = contract();
        let doc = "12345678-aaaa-bbbb-cccc-123456789abc";
        let mut msg = json!({"type":"dashboardLock.policy","id":"one","documentId":doc,
            "epoch":7,"version":1,"pinEnabled":true,"timeoutSeconds":0});
        assert_eq!(
            parse(&c, &envelope(msg.clone()), "secret"),
            Some(Request::Dashboard {
                epoch: 7,
                document: doc.into(),
                action: DashboardAction::Policy {
                    pin: true,
                    seconds: 0
                },
            })
        );
        assert_eq!(parse(&c, &envelope(msg.clone()), "other"), None);
        msg["version"] = json!(2);
        assert_eq!(parse(&c, &envelope(msg.clone()), "secret"), None);
        msg["version"] = json!(1);
        msg["pinEnabled"] = json!(false);
        assert_eq!(parse(&c, &envelope(msg.clone()), "secret"), None);
        msg["type"] = json!("dashboardLock.unlocked");
        assert!(matches!(
            parse(&c, &envelope(msg), "secret"),
            Some(Request::Unsupported(_))
        ));
    }

    #[test]
    fn a_window_message_needs_the_nonce_a_version_a_document_and_a_known_shape() {
        use crate::window_host::Message;
        let c = contract();
        let menu = json!({"type":"window.menu","id":"one","epoch":7,"version":1,
            "items":[{"id":"home","label":"home"}]});
        let read = |message: &Value, nonce| parse(&c, &envelope(message.clone()), nonce);
        assert_eq!(
            read(&menu, "secret"),
            Some(Request::Window {
                epoch: 7,
                message: Message::Menu
            })
        );
        assert_eq!(read(&menu, "other"), None);
        for (field, value) in [
            ("version", json!(2)),
            ("version", Value::Null),
            ("epoch", Value::Null),
            ("epoch", json!("7")),
            ("id", Value::Null),
        ] {
            let mut message = menu.clone();
            message[field] = value;
            assert_eq!(read(&message, "secret"), None, "{field}");
        }
        for (field, value) in [
            ("items", json!([{"id":"home"}])),
            ("items", Value::Null),
            ("type", json!("window.close")),
        ] {
            let mut message = menu.clone();
            message[field] = value;
            assert_eq!(
                read(&message, "secret"),
                Some(Request::Unsupported("one".into())),
                "{field}"
            );
        }
    }

    #[test]
    fn a_page_lock_reaches_the_app_as_its_own_versioned_document_message() {
        let c = contract();
        let doc = "12345678-aaaa-bbbb-cccc-123456789abc";
        let mut msg = json!({"type":"host.tile.lockEngaged","id":"one","documentId":doc,
            "epoch":3,"version":1});
        assert_eq!(
            parse(&c, &envelope(msg.clone()), "secret"),
            Some(Request::Dashboard {
                epoch: 3,
                document: doc.into(),
                action: DashboardAction::LockEngaged,
            })
        );
        assert_eq!(parse(&c, &envelope(msg.clone()), "other"), None);
        msg["version"] = json!(2);
        assert_eq!(parse(&c, &envelope(msg.clone()), "secret"), None);
        msg["version"] = json!(1);
        msg["documentId"] = json!("not-a-document");
        assert_eq!(parse(&c, &envelope(msg), "secret"), None);
    }

    #[test]
    fn the_bundled_contract_is_version_two() {
        let c = contract();
        assert_eq!(c.version, 2);
        assert_eq!(c.capability, "solstoneJournalHost");
        assert_eq!(c.pick, "import.pick");
        assert_eq!(c.context_max_bytes, 16_384);
        assert_eq!(
            import_contract(br#"{"version":3}"#),
            Err(HostContractError::Unsupported)
        );
        assert_eq!(import_contract(b"{"), Err(HostContractError::Malformed));
    }

    #[test]
    fn only_this_windows_adapter_is_answered() {
        let c = contract();
        let message = json!({"type": "host.ready"});
        assert_eq!(
            parse(&c, &envelope(message.clone()), "secret"),
            Some(Request::Ready)
        );
        assert!(parse(&c, &envelope(message.clone()), "other").is_none());
        for broken in [
            header(json!({"message": message})),
            header(json!({"nonce": "secret", "message": "pick"})),
            header(json!("a string")),
            "%zz".to_owned(),
            "%FF%FE".to_owned(),
            "has space".to_owned(),
            header(json!({"nonce": "secret", "pad": "x".repeat(70_000)})),
        ] {
            assert!(parse(&c, &broken, "secret").is_none(), "{broken:.80}");
        }
    }

    #[test]
    fn the_kits_cases_get_the_contract_answers() {
        // contracts/journal-web-host/conformance/cases.json in the journal.
        assert_eq!(
            request(json!({"type": "future.example", "id": "unknown-1", "future": 1})),
            Request::Unsupported("unknown-1".into())
        );
        assert_eq!(
            request(
                json!({"type": "import.pick", "id": "invalid-1", "area": "quick",
                           "multiple": true, "accept": [], "context": []})
            ),
            Request::Refused("invalid-1".into())
        );
        let Request::Pick(pick) = request(json!({"type": "import.pick", "id": "pick-1",
            "area": "quick", "accept": [".txt", "text/plain"], "multiple": true,
            "future": {"ignore": true},
            "context": {"setting": "host conformance", "future": {"preserve": true}}}))
        else {
            panic!("pick expected");
        };
        assert_eq!(pick.id, "pick-1");
        assert_eq!(pick.area, "quick");
        assert!(pick.multiple);
        assert_eq!(pick.drop, None);
        assert_eq!(
            Value::Object(pick.context),
            json!({"setting": "host conformance", "future": {"preserve": true}})
        );
        assert_eq!(
            picker_filter(&pick.accept),
            Some(("*.txt".into(), "*.txt".into()))
        );
    }

    #[test]
    fn a_pick_is_refused_unless_every_field_is_usable() {
        let base = json!({"type": "import.pick", "id": "p", "area": "apple_health",
                          "accept": [".zip"], "multiple": false, "context": {}});
        assert!(matches!(request(base.clone()), Request::Pick(_)));
        let mut cases = Vec::new();
        for (key, value) in [
            ("area", json!("")),
            ("area", json!("line\r\nbreak")),
            ("area", json!("x".repeat(97))),
            ("context", json!(null)),
            ("context", json!({"big": "x".repeat(16_400)})),
            ("multiple", json!("yes")),
            ("accept", json!(".zip")),
            ("drop", json!(7)),
            ("drop", json!("")),
        ] {
            let mut message = base.clone();
            message[key] = value;
            cases.push(message);
        }
        for message in cases {
            assert_eq!(
                request(message.clone()),
                Request::Refused("p".into()),
                "{message}"
            );
        }
        let mut dropped = base.clone();
        dropped["drop"] = json!("token");
        let Request::Pick(pick) = request(dropped) else {
            panic!("pick expected")
        };
        assert_eq!(pick.drop.as_deref(), Some("token"));
        let mut no_id = base;
        no_id["id"] = json!(5);
        assert_eq!(request(no_id), Request::Unsupported(String::new()));
    }

    #[test]
    fn status_reads_name_only_an_item_this_app_could_have_issued() {
        let item = "a".repeat(64);
        assert_eq!(
            request(json!({"type": "host.status", "item": item})),
            Request::Status(Some(item))
        );
        for bad in [
            json!("A".repeat(64)),
            json!("a".repeat(63)),
            json!("../x"),
            json!(1),
        ] {
            assert_eq!(
                request(json!({"type": "host.status", "item": bad})),
                Request::Status(None)
            );
        }
    }

    #[test]
    fn the_picker_filter_takes_extensions_and_never_a_pattern() {
        let accept: Vec<String> = [".ics", ".ZIP", "application/zip", ".*", "*.exe", ".a;b", ""]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(
            picker_filter(&accept),
            Some(("*.ics, *.zip".into(), "*.ics;*.zip".into()))
        );
        assert_eq!(picker_filter(&["text/plain".into()]), None);
        assert_eq!(picker_filter(&[]), None);
    }

    #[test]
    fn replies_carry_the_request_id_and_only_what_happened() {
        let c = contract();
        let queued = pick_reply(
            &c,
            "pick-1",
            Outcome::Queued,
            &[Accepted {
                item: "b".repeat(64),
                name: "sample.txt".into(),
            }],
            &[Declined {
                name: "folder".into(),
                reason: "why".into(),
            }],
            None,
        );
        assert_eq!(
            queued,
            json!({"type": "import.reply", "id": "pick-1", "outcome": "queued",
                   "items": [{"item": "b".repeat(64), "name": "sample.txt"}],
                   "refused": [{"name": "folder", "reason": "why"}]})
        );
        assert_eq!(
            pick_reply(&c, "x", Outcome::Busy, &[], &[], None),
            json!({"type": "import.reply", "id": "x", "outcome": "busy"})
        );
        assert_eq!(
            unsupported_reply(&c, "u"),
            json!({"type": "unsupported", "id": "u"})
        );
        let reply = json!({"state": "waiting", "name": "r\u{e9}sum\u{e9} + notes.txt"});
        let sent = reply_header(&reply);
        assert!(sent.bytes().all(|b| b.is_ascii_graphic()));
        // The adapter reads it with decodeURIComponent after turning + into a space.
        let back: Value =
            serde_json::from_str(&decode(&sent.replace('+', " ").replace(' ', "%20")).unwrap())
                .unwrap();
        assert_eq!(back, reply);
    }

    #[test]
    fn the_adapter_is_bound_to_the_top_document_on_the_paired_origin() {
        let origin =
            JournalOrigin::from_url(&Url::parse("http://127.0.0.1:61234/x").unwrap()).unwrap();
        let script = page_script(bundled_import_contract(), &origin, "n\"once");
        assert!(script.contains("window !== window.top || location.origin !== origin"));
        assert!(script.contains(
            r#", "http://127.0.0.1:61234", "n\"once", "/_solstone/import-host", "x-solstone-host", "x-solstone-reply", null, "#
        ));
        assert_eq!(
            endpoint(&origin),
            "http://127.0.0.1:61234/_solstone/import-host"
        );
        assert!(script.contains(r#""capability":"solstoneJournalHost""#));
        let https =
            JournalOrigin::from_url(&Url::parse("https://journal.example/").unwrap()).unwrap();
        assert_eq!(https.ascii(), "https://journal.example");
        let c = contract();
        assert_eq!(
            drop_script(&c, "t"),
            r#"window.dispatchEvent(new CustomEvent("solstone-journal-host-drop", {cancelable:true, detail:{token:"t"}}));"#
        );
        assert!(script.contains(r#""prepare":"auth.prepare""#));
        assert!(script.contains(r#""authorize":"auth.authorize""#));
        assert!(script.contains(r#""cancel":"auth.cancel""#));
        assert!(script.contains("status.review_required === true"));
        assert!(script.contains("allReview ? 2000 : 400"));
        assert!(script.contains("/_solstone/offline?next="));
        assert!(script.contains("supported:Boolean(supported)"));
    }

    #[test]
    fn tile_open_is_a_request_only_where_the_window_offers_it() {
        let c = contract();
        let tiles = tile_host::tile_contract(tile_host::bundled_tile_contract()).unwrap();
        let parse_tiles = |message: Value, offered: bool| {
            parse_with_tiles(
                &c,
                None,
                None,
                offered.then_some(&tiles),
                &envelope(message),
                "secret",
            )
        };
        let open =
            json!({"type":"tile.open","id":"tile-1-1","tileId":"tl_0123456789abcdef01234567"});
        assert_eq!(
            parse_tiles(open.clone(), true),
            Some(Request::TileOpen(TileOpen {
                id: "tile-1-1".into(),
                tile_id: "tl_0123456789abcdef01234567".into(),
            }))
        );
        // Without the tile contract it is an unknown type, answered unsupported.
        assert_eq!(
            parse_tiles(open, false),
            Some(Request::Unsupported("tile-1-1".into()))
        );
        // No id: the J1 shape requires one. The old field never counts.
        assert_eq!(
            parse_tiles(
                json!({"type":"tile.open","requestId":"r","tileId":"tl_0123456789abcdef01234567"}),
                true
            ),
            Some(Request::Unsupported(String::new()))
        );
        assert_eq!(
            parse_tiles(json!({"type":"host.tiles"}), true),
            Some(Request::Tiles)
        );
        assert_eq!(
            parse_tiles(json!({"type":"host.tiles"}), false),
            Some(Request::Unsupported(String::new()))
        );
        // The default parse never offers tiles.
        assert_eq!(
            parse(&c, &envelope(json!({"type":"host.tiles"})), "secret"),
            Some(Request::Unsupported(String::new()))
        );
    }

    #[test]
    fn the_adapter_carries_the_tile_contract_only_when_asked_and_advertises_it_only_when_on() {
        let origin =
            JournalOrigin::from_url(&Url::parse("http://127.0.0.1:61234/x").unwrap()).unwrap();
        let plain = page_script(bundled_import_contract(), &origin, "n");
        assert!(plain.contains(", null, \"http://127.0.0.1:61234\""));
        let with = page_script_with_tiles(
            bundled_import_contract(),
            None,
            None,
            Some(tile_host::bundled_tile_contract()),
            &origin,
            "master-secret",
            Some("tiles-secret"),
        );
        assert!(with.contains(r#""open":"tile.open""#));
        assert!(with.contains("get types() { return tilesOn ? withTiles : allTypes; }"));
        assert!(with.contains("post({type:'host.tiles'}).then(reply => {"));
        assert!(with.contains("window.addEventListener('solstone-tiles-' + tilesNonce"));
        assert!(with.contains(
            "return tilesOn ? await post(message) : {type:contract.unsupported, id:message.id};"
        ));
        let push = tiles_availability_script("tiles-secret", &origin, true, 7);
        assert!(push
            .contains("window !== window.top || location.origin !== \"http://127.0.0.1:61234\""));
        assert!(push.contains("\"solstone-tiles-tiles-secret\""));
        assert!(push.contains("nonce:\"tiles-secret\""));
        assert!(push.contains("on:true"));
        assert!(push.contains("version:7"));
        // The dedicated live-availability push never carries the master bridge nonce.
        assert!(!push.contains("master-secret"));
        let push_off = tiles_availability_script("tiles-secret", &origin, false, 8);
        assert!(push_off.contains("on:false"));
        assert!(push_off.contains("version:8"));
        assert!(!push_off.contains("master-secret"));
    }

    #[test]
    fn auth_messages_route_only_with_valid_nonce_and_id() {
        let c = contract();
        let auth = auth_host::auth_contract(auth_host::bundled_auth_contract()).unwrap();
        let prep_hdr = envelope(json!({
            "type": "auth.prepare",
            "id": "p-1",
            "preferences": [{"mode": "loopback", "host": "127.0.0.1", "path": "/cb"}]
        }));
        assert!(matches!(
            parse_with_auth(&c, Some(&auth), &prep_hdr, "secret"),
            Some(Request::Auth(AuthMessage::Prepare { id, .. })) if id == "p-1"
        ));
        assert!(parse_with_auth(&c, Some(&auth), &prep_hdr, "wrong-nonce").is_none());

        let auth_hdr = envelope(json!({
            "type": "auth.authorize",
            "id": "a-1",
            "session_id": "s1",
            "authorize_url": "https://provider.example/auth",
            "expected_state": "st"
        }));
        assert!(matches!(
            parse_with_auth(&c, Some(&auth), &auth_hdr, "secret"),
            Some(Request::Auth(AuthMessage::Authorize { id, .. })) if id == "a-1"
        ));

        let cancel_hdr = envelope(json!({
            "type": "auth.cancel",
            "id": "c-1"
        }));
        assert!(matches!(
            parse_with_auth(&c, Some(&auth), &cancel_hdr, "secret"),
            Some(Request::Auth(AuthMessage::Cancel { id, .. })) if id == "c-1"
        ));

        let no_id = envelope(json!({"type": "auth.prepare"}));
        assert_eq!(
            parse_with_auth(&c, Some(&auth), &no_id, "secret"),
            Some(Request::Unsupported(String::new()))
        );
    }

    #[test]
    fn export_messages_route_with_valid_nonce_and_id() {
        let c = contract();
        let sha = "b".repeat(64);
        let start_hdr = envelope(json!({
            "type": "export.start",
            "id": "x-1",
            "export_id": "exp_win_1",
            "download_path": "/app/export/api/ready/exp_win_1/download",
            "filename": "solstone-journal-2026-11-26.zip",
            "size_bytes": 4096,
            "sha256": sha,
            "etag": "\"sha256-win\""
        }));
        assert!(matches!(
            parse(&c, &start_hdr, "secret"),
            Some(Request::Export(ExportMessage::Start(req))) if req.id == "x-1" && req.export_id == "exp_win_1"
        ));
        assert!(parse(&c, &start_hdr, "wrong").is_none());

        let space_hdr = envelope(json!({"type": "export.device_space", "id": "sp-1"}));
        assert!(matches!(
            parse(&c, &space_hdr, "secret"),
            Some(Request::Export(ExportMessage::DeviceSpace { id })) if id == "sp-1"
        ));

        let origin =
            JournalOrigin::from_url(&Url::parse("http://127.0.0.1:61234/x").unwrap()).unwrap();
        let script = page_script(bundled_import_contract(), &origin, "nonce");
        assert!(script.contains(r#""start":"export.start""#));
        assert!(script.contains(r#""deviceSpace":"export.device_space""#));
    }

    #[test]
    fn social_join_host_actions_require_valid_nonce() {
        let c = contract();
        let retry = envelope(json!({"type": "host.social_join.retry"}));
        let discard = envelope(json!({"type": "host.social_join.discard"}));
        assert_eq!(parse(&c, &retry, "secret"), Some(Request::SocialJoinRetry));
        assert_eq!(
            parse(&c, &discard, "secret"),
            Some(Request::SocialJoinDiscard)
        );
        assert!(parse(&c, &retry, "wrong").is_none());
        assert!(parse(&c, &discard, "wrong").is_none());

        let origin =
            JournalOrigin::from_url(&Url::parse("http://127.0.0.1:61234/x").unwrap()).unwrap();
        let script = page_script(bundled_import_contract(), &origin, "nonce");
        assert!(script.contains("location.pathname === '/_solstone/social-join'"));
        assert!(script.contains("host.social_join.retry"));
        assert!(script.contains("host.social_join.discard"));
    }
}
