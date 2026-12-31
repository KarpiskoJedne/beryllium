'use strict';

const net = require('net');
const fs = require('fs');

const HOST = process.env.MC_HOST || 'localhost';
const PORT = Number(process.env.MC_PORT || 25565);
const USERNAME = process.env.MC_USERNAME || 'E2EBot';
const PROTOCOL_VERSION = Number(process.env.MC_PROTOCOL_VERSION || 779);
const DEBUG_FILE = process.env.MC_DEBUG_FILE;
const TIMEOUT_MS = Number(process.env.MC_DEBUG_TIMEOUT_MS || 15000);

const log = (msg) => {
  const line = `[${new Date().toISOString()}] ${msg}`;
  console.log(line);
};

const writeVarInt = (buf, value) => {
  let v = value;
  do {
    let byte = v & 0x7f;
    v >>>= 7;
    if (v !== 0) {
      byte |= 0x80;
    }
    buf.push(byte);
  } while (v !== 0);
};

const writeString = (buf, str) => {
  const bytes = Buffer.from(str, 'utf8');
  writeVarInt(buf, bytes.length);
  buf.push(...bytes);
};

const readVarInt = (buf, offset) => {
  let result = 0;
  let shift = 0;
  let byte;
  let i = offset;
  do {
    if (i >= buf.length) {
      return { value: null, offset: i, ok: false };
    }
    byte = buf[i];
    result |= (byte & 0x7f) << shift;
    shift += 7;
    i += 1;
  } while (byte & 0x80);
  return { value: result, offset: i, ok: true };
};

const hexDump = (buf, prefix = '') => {
  const lines = [];
  for (let i = 0; i < buf.length; i += 16) {
    const chunk = buf.slice(i, i + 16);
    const hex = chunk.toString('hex').match(/.{1,2}/g).join(' ');
    const ascii = chunk.toString('utf8').replace(/[^\x20-\x7e]/g, '.');
    lines.push(`${prefix}${i.toString(16).padStart(4, '0')}: ${hex.padEnd(47, ' ')}  ${ascii}`);
  }
  return lines.join('\n');
};

const result = {
  host: HOST,
  port: PORT,
  protocolVersion: PROTOCOL_VERSION,
  username: USERNAME,
  status: 'unknown',
  sent: [],
  received: [],
  error: null,
  handshakeSent: false,
  loginSent: false,
  loginSuccessReceived: false,
  disconnectReceived: false,
  exitCode: 0,
};

let settled = false;
let client = null;
let buffer = Buffer.alloc(0);
let startTime = null;

function finish(status, error, code) {
  if (settled) return;
  settled = true;
  result.status = status;
  result.error = error;
  result.exitCode = code;
  if (DEBUG_FILE) {
    try {
      fs.writeFileSync(DEBUG_FILE, JSON.stringify(result, null, 2));
    } catch (_) {}
  }
  try {
    if (client) client.destroy();
  } catch (_) {}
  process.exit(code);
}

function sendRaw(name, buf) {
  if (!client || client.destroyed) return;
  const data = Buffer.from(buf);
  client.write(data);
  result.sent.push({ name, bytes: data.length, hex: data.toString('hex'), time: Date.now() - startTime });
  log(`>>> ${name} (${data.length} bytes)`);
  log(hexDump(data, '    '));
}

function receiveRaw(data) {
  buffer = Buffer.concat([buffer, data]);
  // Try to parse one or more length-prefixed frames from the buffer.
  let offset = 0;
  while (offset < buffer.length) {
    const start = offset;
    const { value: len, offset: afterLen, ok } = readVarInt(buffer, offset);
    if (!ok) break; // need more bytes
    offset = afterLen;
    if (buffer.length - offset < len) {
      offset = start; // reset, wait for full frame
      break;
    }
    const frame = buffer.slice(offset, offset + len);
    offset += len;
    const { value: packetId, offset: afterId, ok: ok2 } = readVarInt(frame, 0);
    if (!ok2) continue;
    const body = frame.slice(afterId);
    result.received.push({
      packet_id: packetId,
      bytes: frame.length,
      hex: frame.toString('hex'),
      time: Date.now() - startTime,
    });
    log(`<<< packet 0x${packetId.toString(16).padStart(2, '0')} (${frame.length} bytes)`);
    log(hexDump(frame, '    '));
  }
  buffer = buffer.slice(offset);
}

client = new net.Socket();
client.setTimeout(TIMEOUT_MS);
client.connect(PORT, HOST, () => {
  startTime = Date.now();
  log(`Connected to ${HOST}:${PORT}`);

  // Handshake (next state = 2 -> login)
  const handshake = [];
  writeVarInt(handshake, PROTOCOL_VERSION);
  writeString(handshake, HOST);
  handshake.push((PORT >> 8) & 0xff, PORT & 0xff);
  writeVarInt(handshake, 2); // next state: login
  const handshakeFrame = [];
  writeVarInt(handshakeFrame, handshake.length);
  handshakeFrame.push(...handshake);
  sendRaw('Handshake (next=login)', handshakeFrame);
  result.handshakeSent = true;

  // Login Start
  const loginStart = [];
  writeString(loginStart, USERNAME);
  const loginStartFrame = [];
  writeVarInt(loginStartFrame, loginStart.length);
  loginStartFrame.push(...loginStart);
  sendRaw('Login Start', loginStartFrame);
  result.loginSent = true;
});

client.on('data', (data) => {
  receiveRaw(data);
});

client.on('end', () => {
  log('Connection ended by server');
  if (!result.loginSuccessReceived && !result.disconnectReceived) {
    finish('end_before_login', 'server closed connection before login success', 1);
  } else {
    finish('end_after_login', null, 0);
  }
});

client.on('error', (err) => {
  log(`Socket error: ${err.message}`);
  finish('socket_error', err.message, 2);
});

client.on('timeout', () => {
  log('Socket timeout');
  finish('timeout', 'no response within timeout', 3);
  client.destroy();
});

setTimeout(() => {
  if (!settled) {
    finish('timeout', 'overall timeout', 4);
  }
}, TIMEOUT_MS);
