// Observer's side of a player view, inside FXServer. Observer asks, on loopback, for the views it
// wants and takes what the watched players' games uploaded; this script tells each game to start
// or stop, and keeps what it uploads until Observer takes it.
//
// Observer also names the players whose games keep the last minutes of their view. When one of
// them dies or kills, as the victim's game tells it, this script asks each of their games for
// those minutes and keeps the clips until Observer takes them, as one recording of that death.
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
// What one part of a clip may carry, and what the recordings keep for Observer before the oldest go.
const CLIP_PART_MAX_BYTES = 1024 * 1024;
const RECORDINGS_PENDING_MAX_BYTES = 32 * 1024 * 1024;
// Observer gives up on a recording's missing clips after a minute: this script, a little later.
const RECORDING_KEPT_MS = 90 * 1000;
// A game tells one death of its player in this time at most.
const DEATH_EVERY_MS = 3000;
const CORS = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'POST, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type',
};

const views = new Map();
const tokens = new Map();
// The players whose games keep a buffer, with what they were told; each player's clip token, for as
// long as they are connected; the recordings not yet all taken; when each player last died.
const buffers = new Map();
const clipTokens = new Map();
const recordings = new Map();
const deaths = new Map();
let killerClips = true;
let dropped = 0;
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

function clipTokenOf(player) {
  for (const [token, holder] of clipTokens) {
    if (holder === player) return token;
  }
  const token = crypto.randomBytes(16).toString('hex');
  clipTokens.set(token, player);
  return token;
}

// Tells the games Observer names to keep a buffer, with its settings, and the others to stop.
function reconcileBuffers(asked) {
  const settings = asked && typeof asked === 'object' ? asked : {};
  const players = Array.isArray(settings.players) ? settings.players : [];
  killerClips = settings.killer !== false;
  const wanted = new Set();
  for (const id of players) {
    const player = Number(id);
    if (!Number.isInteger(player) || player <= 0 || !GetPlayerName(String(player))) continue;
    wanted.add(player);
    const ask = {
      token: clipTokenOf(player),
      minutes: bounded(settings.minutes, 1, 5),
      width: bounded(settings.width, 160, 1280),
      height: bounded(settings.height, 90, 720),
      fps: bounded(settings.fps, 1, 30),
      kbps: bounded(settings.kbps, 100, 2500),
    };
    const told = buffers.get(player);
    if (told && JSON.stringify(told) === JSON.stringify(ask)) continue;
    buffers.set(player, ask);
    emitNet(`${RESOURCE}:buffer`, player, ask);
  }
  for (const player of [...buffers.keys()]) {
    if (wanted.has(player)) continue;
    buffers.delete(player);
    if (GetPlayerName(String(player))) emitNet(`${RESOURCE}:unbuffer`, player);
  }
}

// Half the player's round trip, as FXServer measures it: the way a message takes to or from them.
function oneWayMs(player) {
  const ping = Number(GetPlayerPing(String(player)));
  return Number.isFinite(ping) && ping > 0 ? Math.round(ping / 2) : 0;
}

function recordingHasNews(known) {
  if (!known.told) return true;
  for (const part of known.parts.values()) {
    if (part.pending.length > 0 || (part.done && !part.toldDone)) return true;
  }
  return false;
}

function hasNews() {
  for (const known of views.values()) {
    if (known.pending.length > 0 || !known.told) return true;
  }
  for (const known of recordings.values()) {
    if (recordingHasNews(known)) return true;
  }
  return dropped > 0;
}

function recordingsPendingBytes() {
  let bytes = 0;
  for (const known of recordings.values()) {
    for (const part of known.parts.values()) bytes += part.pendingBytes;
  }
  return bytes;
}

// Drops the oldest recordings that hold clips Observer has not taken, until `bytes` more fit.
function makeRoom(bytes) {
  for (const [id, known] of recordings) {
    if (recordingsPendingBytes() + bytes <= RECORDINGS_PENDING_MAX_BYTES) return;
    if ([...known.parts.values()].every((part) => part.pendingBytes === 0)) continue;
    recordings.delete(id);
    dropped += 1;
  }
}

function takeRecordings() {
  const out = [];
  for (const known of recordings.values()) {
    if (!recordingHasNews(known)) continue;
    const parts = [];
    for (const [role, part] of known.parts) {
      parts.push({ role, done: part.done, records: Buffer.concat(part.pending).toString('base64') });
      part.pending = [];
      part.pendingBytes = 0;
      part.toldDone = part.done;
    }
    out.push({ id: known.id, victim: known.victim, killer: known.killer, cause: known.cause, at: known.at, parts });
    known.told = true;
  }
  for (const [id, known] of recordings) {
    if ([...known.parts.values()].every((part) => part.toldDone)) recordings.delete(id);
  }
  return out;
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
  const made = takeRecordings();
  reply(res, 200, { views: out, recordings: made, dropped });
  dropped = 0;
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

// A part of a clip, in order: one the script already has is taken again without being kept twice.
function clip(req, res, token, query) {
  const player = clipTokens.get(token);
  const recording = recordings.get(query.get('recording') || '');
  const part = recording && recording.parts.get(query.get('role') || '');
  if (player === undefined || !part || part.player !== player || part.done) {
    reply(res, 410, {}, CORS);
    return;
  }
  const index = Number(query.get('part'));
  req.setDataHandler((data) => {
    const body = Buffer.from(data);
    if (!Number.isInteger(index) || index > part.next) {
      reply(res, 409, {}, CORS);
      return;
    }
    if (index < part.next) {
      reply(res, 200, {}, CORS);
      return;
    }
    const found = body.length <= CLIP_PART_MAX_BYTES ? records(body) : null;
    if (!found || found.some(({ kind }) => kind === REPORT)) {
      reply(res, 400, {}, CORS);
      return;
    }
    makeRoom(body.length);
    if (!recordings.has(recording.id) || recordingsPendingBytes() + body.length > RECORDINGS_PENDING_MAX_BYTES) {
      if (recordings.delete(recording.id)) dropped += 1;
      reply(res, 410, {}, CORS);
      if (hasNews()) release();
      return;
    }
    part.pending.push(body);
    part.pendingBytes += body.length;
    part.next += 1;
    if (query.get('last') === '1') part.done = true;
    reply(res, 200, {}, CORS);
    if (hasNews()) release();
  }, 'binary');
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
  // FXServer hands the path as it was asked, query included.
  const url = new URL(String(req.path || '/'), 'http://resource');
  const [, kind, token] = url.pathname.split('/');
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
  if (kind === 'clip') {
    clip(req, res, token || '', url.searchParams);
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
    reconcileBuffers(asked && asked.buffer);
    if (hasNews()) {
      answer(res);
      return;
    }
    held = { res, timer: setTimeout(release, HOLD_MS) };
  });
});

setInterval(() => {
  const now = Date.now();
  if ((views.size > 0 || buffers.size > 0 || recordings.size > 0) && now - askedAt > ORPHANED_MS) {
    for (const known of [...views.values()]) end(known, 'stopped');
    views.clear();
    reconcileBuffers(null);
    recordings.clear();
    dropped = 0;
    return;
  }
  for (const [id, known] of recordings) {
    if (now - known.at > RECORDING_KEPT_MS) recordings.delete(id);
  }
  for (const known of views.values()) {
    if (known.state !== 'ended' && now > known.until) end(known, 'timeUp');
  }
  if (hasNews()) release();
}, 1000);

// The victim's game tells its death, and who killed them if that was a player, who must still be
// connected. A recording is made only when one of them keeps a buffer.
onNet(`${RESOURCE}:died`, (death) => {
  const victim = Number(global.source);
  const now = Date.now();
  if (!victim || now - (deaths.get(victim) || 0) < DEATH_EVERY_MS) return;
  deaths.set(victim, now);
  const told = death && typeof death === 'object' ? death : {};
  const named = Number(told.killer);
  const killer =
    Number.isInteger(named) && named > 0 && named !== victim && GetPlayerName(String(named)) ? named : null;
  const roles = [];
  if (buffers.has(victim)) roles.push(['victim', victim]);
  if (killer !== null && killerClips && buffers.has(killer)) roles.push(['killer', killer]);
  if (roles.length === 0) return;
  const id = crypto.randomBytes(12).toString('hex');
  const parts = new Map();
  for (const [role, player] of roles) {
    parts.set(role, { player, next: 0, done: false, toldDone: false, pending: [], pendingBytes: 0 });
  }
  const cause = typeof told.cause === 'number' && Number.isFinite(told.cause) ? told.cause >>> 0 : null;
  recordings.set(id, { id, victim, killer, cause, at: now, told: false, parts });
  // The victim's game saw its death one way before the server heard of it.
  const diedAt = now - oneWayMs(victim);
  for (const [role, player] of roles) {
    emitNet(`${RESOURCE}:dump`, player, { recording: id, role, at: now, death: diedAt, delayMs: oneWayMs(player) });
  }
  if (hasNews()) release();
});

// A game whose script started after it was told to keep a buffer is told again.
onNet(`${RESOURCE}:ready`, () => {
  const player = Number(global.source);
  const ask = buffers.get(player);
  if (ask) emitNet(`${RESOURCE}:buffer`, player, ask);
});

on('playerDropped', () => {
  const player = Number(global.source);
  for (const known of views.values()) {
    if (known.player === player) end(known, 'left');
  }
  buffers.delete(player);
  deaths.delete(player);
  for (const [token, holder] of clipTokens) {
    if (holder === player) clipTokens.delete(token);
  }
  // What a leaving game had sent of its clip is all there will be.
  for (const known of recordings.values()) {
    for (const part of known.parts.values()) {
      if (part.player === player) part.done = true;
    }
  }
  if (hasNews()) release();
});
