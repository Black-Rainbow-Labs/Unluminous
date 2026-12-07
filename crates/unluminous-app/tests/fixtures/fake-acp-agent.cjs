// A stand-in for an agent that speaks the Agent Client Protocol, such as Umbra (`task-3297`).
//
// It answers `initialize` and `session/new`, and each `session/prompt` with one message saying what it was asked
// and how many turns it has taken, then ends the turn. Its first argument (or `FAKE_ACP_DELAY`) is how many milliseconds a turn takes,
// so a test can look at a ticket while its agent is answering. Every request it does not know is refused the way
// the protocol says to.
const lines = require('readline').createInterface({ input: process.stdin });
const send = (message) => process.stdout.write(JSON.stringify(message) + '\n');
let turns = 0;
lines.on('line', (line) => {
  let message;
  try {
    message = JSON.parse(line);
  } catch {
    return;
  }
  if (message.method === 'initialize') {
    send({ jsonrpc: '2.0', id: message.id, result: { protocolVersion: 1, agentCapabilities: {}, authMethods: [] } });
  } else if (message.method === 'session/new') {
    send({ jsonrpc: '2.0', id: message.id, result: { sessionId: 'fake-session' } });
  } else if (message.method === 'session/prompt') {
    turns += 1;
    const asked = (message.params.prompt || []).map((part) => part.text || '').join(' ');
    send({
      jsonrpc: '2.0',
      method: 'session/update',
      params: {
        sessionId: message.params.sessionId,
        update: {
          sessionUpdate: 'agent_message_chunk',
          content: { type: 'text', text: `turn ${turns} heard: ${asked.slice(0, 60)}` },
        },
      },
    });
    const delay = Number(process.argv[2] || process.env.FAKE_ACP_DELAY || 50);
    setTimeout(() => send({ jsonrpc: '2.0', id: message.id, result: { stopReason: 'end_turn' } }), delay);
  } else if (message.id !== undefined && message.method) {
    send({ jsonrpc: '2.0', id: message.id, error: { code: -32601, message: `no ${message.method}` } });
  }
});
