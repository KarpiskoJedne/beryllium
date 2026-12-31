'use strict';

const { createBot } = require('mineflayer');
const fs = require('fs');

const HOST = process.env.MC_HOST || 'localhost';
const PORT = Number(process.env.MC_PORT || 25565);
const USERNAME = process.env.MC_USERNAME || 'E2EBot';
const VERSION = process.env.MC_VERSION || '26.4.1';
const RESULT_FILE = process.env.MC_RESULT_FILE;
const CONNECT_TIMEOUT_MS = Number(process.env.MC_CONNECT_TIMEOUT_MS || 25000);

const result = {
  host: HOST,
  port: PORT,
  username: USERNAME,
  version: VERSION,
  status: 'unknown',
  events: [],
  error: null,
  spawned: false,
  connected: false,
  exitCode: 0,
};

let settled = false;
let bot = null;

function event(name, detail) {
  result.events.push({ name, detail: String(detail), time: Date.now() });
  console.log(JSON.stringify({ t: 'event', name, detail }));
}

function finish(status, error, code) {
  if (settled) {
    return;
  }
  settled = true;
  result.status = status;
  result.error = error;
  result.exitCode = code;
  if (bot) {
    try {
      bot.end('e2e');
    } catch (_) {}
  }
  if (RESULT_FILE) {
    try {
      fs.writeFileSync(RESULT_FILE, JSON.stringify(result, null, 2));
    } catch (_) {}
  }
  process.exit(code);
}

const opts = {
  host: HOST,
  port: PORT,
  username: USERNAME,
  version: VERSION,
  hideErrors: true,
  logErrors: false,
};

try {
  bot = createBot(opts);
} catch (e) {
  finish('create_bot_error', String(e && e.message || e), 2);
}

bot.on('connect', () => {
  result.connected = true;
  event('connect');
});

bot.on('login', () => {
  event('login');
});

bot.on('spawn', () => {
  result.spawned = true;
  event('spawn');
});

bot.on('end', (reason) => {
  event('end', reason);
});

bot.on('disconnect', (reason) => {
  event('disconnect', reason);
});

bot.on('error', (err) => {
  const message = String(err && err.message || err);
  event('error', message);
  if (!result.spawned) {
    setTimeout(() => {
      finish('connection_error', message, 1);
    }, 300);
  }
});

bot.once('spawn', () => {
  setTimeout(() => {
    try {
      bot.chat('e2e smoke test');
    } catch (_) {}
    setTimeout(() => {
      finish('success', null, 0);
    }, 800);
  }, 500);
});

setTimeout(() => {
  if (!result.spawned) {
    finish('timeout', 'no spawn event before connect timeout', 3);
  }
}, CONNECT_TIMEOUT_MS);
