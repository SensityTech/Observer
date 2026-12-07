// Observer's side of a player view, inside FXServer. Observer asks, on loopback, for the views it
// wants and takes what the watched players' games uploaded; this script tells each game to start
// or stop, and keeps what it uploads until Observer takes it.
//
// Both go through this resource's HTTP handler, on the server's own endpoint: FXServer serves it
// at `/<resource>/` (citizen-server-impl's ResourceHttpHandler.cpp), and lets one address make 10
// requests a second to it, with a burst of 25, before it refuses that address for 15 seconds
// (KeyedRateLimiter.h): games upload four times a second, and Observer asks as often at most.
const crypto = require('crypto');

// Set by Observer on the console at each start, as it sets `sv_playersToken`: a server convar,
// never sent to players.
const KEY_CONVAR = 'observer_view_key';
const RESOURCE = GetCurrentResourceName();
// What one upload may carry, and what a view keeps for Observer before it drops its oldest.
const UPLOAD_MAX_BYTES = 2 * 1024 * 1024;
const PENDING_MAX_BYTES = 4 * 1024 * 1024;
const RECORD_HEAD = 13;
const KINDS = 4;
const REPORT = 3;
// How long Observer's ask waits for an upload when nothing is pending.
const HOLD_MS = 1000;
// Without an ask from Observer for this long, every view stops: Observer is gone.
const ORPHANED_MS = 15000;
const VIEWS_MAX = 8;
const VIEW_FOR_MAX_MS = 30 * 60 * 1000;
const CORS = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'POST, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type',
};

const views = new Map();
const tokens = new Map();
let askedAt = 0;
let held = null;

function header(req, name) {
  for (const [key, value] of Object.entries(req.headers || {})) {
    if (key.toLowerCase() === name) return String(value);
  }
  return '';
}

function isObserver(req) {
  const key = Buffer.from(GetConvar(KEY_CONVAR, ''));
  const given = Buffer.from(header(req, 'x-observer-key'));
  return key.length >= 32 && given.length === key.length && crypto.timingSafeEqual(given, key);
}

function reply(res, status, body, headers) {
  res.writeHead(status, { 'Content-Type': 'application/json', ...headers });
  res.send(JSON.stringify(body));
}

// The player under `player` while they hold `license`: FiveM for GTAV Enhanced gives a server id
// to the next player as soon as one leaves.
function holds(player, license) {
  const id = String(player);
  if (!GetPlayerName(id)) return false;
  if (typeof license !== 'string' || license === '') return true;
  const wanted = license.toLowerCase();
  return (GetPlayerIdentifiers(id) || []).some((identifier) => String(identifier).toLowerCase() === wanted);
}

function bounded(value, low, high) {
  const number = Math.floor(Number(value));
  return Number.isFinite(number) ? Math.max(low, Math.min(high, number)) : low;
}

function view(ask, state, reason) {
  return {
    id: ask.view,
    player: Number(ask.player),
    token: ask.token,
    state,
    reason,
    told: false,
    gap: false,
    pending: [],
    pendingBytes: 0,
    until: Date.now() + bounded(ask.forMs, 0, VIEW_FOR_MAX_MS),
  };
}

function start(ask) {
  const started = view(ask, 'asking', null);
  views.set(started.id, started);
  tokens.set(started.token, started);
  emitNet(`${RESOURCE}:watch`, started.player, {
    view: started.id,
    token: started.token,
    width: bounded(ask.width, 160, 1280),
    height: bounded(ask.height, 90, 720),
    fps: bounded(ask.fps, 1, 30),
    kbps: bounded(ask.kbps, 100, 2500),
    forMs: started.until - Date.now(),
  });
}

function end(ended, reason) {
  if (ended.state === 'ended') return;
  ended.state = 'ended';
  ended.reason = reason;
  ended.told = false;
  ended.pending = [];
  ended.pendingBytes = 0;
  tokens.delete(ended.token);
  if (GetPlayerName(String(ended.player))) emitNet(`${RESOURCE}:stop`, ended.player, ended.id);
}

// Starts the views Observer asks for and stops those it no longer does.
function reconcile(asks) {
  const wanted = new Set();
  for (const ask of asks.slice(0, VIEWS_MAX)) {
    if (!ask || typeof ask.view !== 'string' || typeof ask.token !== 'string' || ask.token.length < 32) continue;
    wanted.add(ask.view);
    if (views.has(ask.view)) continue;
    if (holds(ask.player, ask.license)) {
      start(ask);
    } else {
      views.set(ask.view, view(ask, 'ended', 'left'));
    }
  }
  for (const known of [...views.values()]) {
    if (!wanted.has(known.id)) {
      end(known, 'stopped');
      views.delete(known.id);
    }
  }
}

function hasNews() {
  for (const known of views.values()) {
    if (known.pending.length > 0 || !known.told) return true;
  }
  return false;
}

function answer(res) {
  const out = [];
  for (const known of views.values()) {
    out.push({
      view: known.id,
      state: known.state,
      reason: known.reason,
      gap: known.gap,
      records: Buffer.concat(known.pending).toString('base64'),
    });
    known.pending = [];
    known.pendingBytes = 0;
    known.gap = false;
    known.told = true;
  }
  reply(res, 200, { views: out });
}

function release() {
  if (!held) return;
  const { res, timer } = held;
  held = null;
  clearTimeout(timer);
  answer(res);
}

// Each record: its kind on one byte (0 a frame, 1 a key frame, 2 the stream's settings, 3 a
// report of the page), its timestamp in microseconds on 8 bytes, its length on 4, then its bytes.
function records(body) {
  const found = [];
  let at = 0;
  while (at < body.length) {
    if (at + RECORD_HEAD > body.length) return null;
    const kind = body.readUInt8(at);
    const length = body.readUInt32LE(at + 9);
    if (kind >= KINDS || at + RECORD_HEAD + length > body.length) return null;
    found.push({
      kind,
      record: body.subarray(at, at + RECORD_HEAD + length),
      data: body.subarray(at + RECORD_HEAD, at + RECORD_HEAD + length),
    });
    at += RECORD_HEAD + length;
  }
  return found;
}

function ingest(into, body) {
  const found = records(body);
  if (!found) return false;
  for (const { kind, record, data } of found) {
    if (kind === REPORT) {
      let report = {};
      try {
        report = JSON.parse(data.toString('utf8'));
      } catch {
        report = {};
      }
      end(into, report.state === 'unsupported' ? 'unsupported' : 'failed');
      return true;
    }
    if (into.pendingBytes + record.length > PENDING_MAX_BYTES) {
      into.pending = [];
      into.pendingBytes = 0;
      into.gap = true;
    }
    into.pending.push(Buffer.from(record));
    into.pendingBytes += record.length;
  }
  if (into.state === 'asking' && found.length > 0) into.state = 'live';
  return true;
}

SetHttpHandler((req, res) => {
  if (req.method === 'OPTIONS') {
    res.writeHead(204, CORS);
    res.send('');
    return;
  }
  const [, kind, token] = String(req.path || '').split('/');
  if (req.method !== 'POST') {
    reply(res, 404, {});
    return;
  }
  if (kind === 'ingest') {
    const into = tokens.get(token || '');
    if (!into) {
      reply(res, 410, {}, CORS);
      return;
    }
    req.setDataHandler((data) => {
      const body = Buffer.from(data);
      if (body.length > UPLOAD_MAX_BYTES || !ingest(into, body)) {
        reply(res, 400, {}, CORS);
        return;
      }
      reply(res, into.state === 'ended' ? 410 : 200, {}, CORS);
      if (hasNews()) release();
    }, 'binary');
    return;
  }
  if (kind !== 'pull' || !isObserver(req)) {
    reply(res, 404, {});
    return;
  }
  req.setDataHandler((text) => {
    let asked;
    try {
      asked = JSON.parse(text);
    } catch {
      reply(res, 400, {});
      return;
    }
    askedAt = Date.now();
    // One ask waits at a time: a new one answers the one before.
    release();
    reconcile(Array.isArray(asked && asked.views) ? asked.views : []);
    if (hasNews()) {
      answer(res);
      return;
    }
    held = { res, timer: setTimeout(release, HOLD_MS) };
  });
});

setInterval(() => {
  const now = Date.now();
  if (views.size > 0 && now - askedAt > ORPHANED_MS) {
    for (const known of [...views.values()]) end(known, 'stopped');
    views.clear();
    return;
  }
  for (const known of views.values()) {
    if (known.state !== 'ended' && now > known.until) end(known, 'timeUp');
  }
  if (hasNews()) release();
}, 1000);

on('playerDropped', () => {
  const player = Number(global.source);
  for (const known of views.values()) {
    if (known.player === player) end(known, 'left');
  }
  if (hasNews()) release();
});
