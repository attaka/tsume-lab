import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { validateReplay } from '../legality.js';
import { replay, ReplayError } from '../position.js';

function fixture(pieces, turn = 'b', hands = '-') {
  const board = Array.from({ length: 9 }, () => Array(9).fill(null));
  for (const [square, piece] of Object.entries(pieces)) {
    board[square.charCodeAt(1) - 97][9 - Number(square[0])] = piece;
  }
  const placement = board.map(rank => rank.map(piece => piece ?? '.').join('')
    .replace(/\.+/g, empty => empty.length)).join('/');
  return `${placement} ${turn} ${hands} 1`;
}

function verify(pieces, moves, turn, hands) {
  return validateReplay(replay(fixture(pieces, turn, hands), moves));
}

const kings = { '9h': 'K', '1b': 'k' };

test('a replay error retains the moves needed to find an earlier violation', () => {
  const sfen = fixture({ ...kings, '5e': 'P' });
  assert.throws(() => replay(sfen, '5e5c 1b1a P*5b'), error => {
    assert.ok(error instanceof ReplayError);
    assert.match(error.message, /3 手目.*持駒/);
    const earlier = validateReplay(error.prefix);
    assert.equal(earlier.status, 'invalid');
    assert.equal(earlier.ply, 1);
    assert.match(earlier.reason, /駒の動き/);
    return true;
  });
});

test('applies piece movement, direction, promoted movement and jumping', () => {
  const examples = [
    ['P', '5e5d', '5e5f'],
    ['L', '5e5c', '5e5f'],
    ['N', '5e4c', '5e4d'],
    ['S', '5e4f', '5e5f'],
    ['G', '5e5f', '5e4f'],
    ['B', '5e7c', '5e5c'],
    ['R', '5e5c', '5e7c'],
    ['+P', '5e5f', '5e4f'],
    ['+L', '5e4e', '5e5c'],
    ['+N', '5e4d', '5e4c'],
    ['+S', '5e5f', '5e4f'],
    ['+B', '5e5d', '5e5c'],
    ['+R', '5e4f', '5e7c'],
  ];
  for (const [piece, allowed, denied] of examples) {
    const pieces = { ...kings, '5e': piece };
    assert.equal(verify(pieces, allowed).status, 'valid', allowed + ' for ' + piece);
    assert.match(verify(pieces, denied).reason, /駒の動き/, denied + ' for ' + piece);
  }
  assert.equal(verify({ ...kings, '5e': 'n', '5f': 'p' }, '5e4g', 'w').status, 'valid');
  assert.match(verify({ ...kings, '5e': 'n' }, '5e4c', 'w').reason, /駒の動き/);
  assert.equal(verify(kings, '9h8i').status, 'valid');
  assert.match(verify(kings, '9h7h').reason, /駒の動き/);
});

test('lance, rook and bishop rays cannot cross either side’s pieces', () => {
  assert.match(verify({ ...kings, '5e': 'L', '5d': 'p' }, '5e5c').reason, /途中に駒/);
  assert.match(verify({ ...kings, '5e': 'R', '5d': 'G' }, '5e5c').reason, /途中に駒/);
  assert.match(verify({ ...kings, '5e': 'B', '6d': 'p' }, '5e7c').reason, /途中に駒/);
  assert.equal(verify({ ...kings, '5e': 'B', '6d': 'p' }, '5e6d').status, 'valid');
});

test('detects king moves into attack, adjacent kings, pins and non-evasion', () => {
  assert.match(verify({ '5e': 'K', '5c': 'k' }, '5e5d').reason, /自玉に王手/);
  const pin = { '5i': 'K', '1a': 'k', '5a': 'r', '5g': 'G' };
  assert.match(verify(pin, '5g4g').reason, /自玉に王手/);
  assert.equal(verify(pin, '5g5f').status, 'valid');
  const check = { '5i': 'K', '1a': 'k', '5a': 'r', '1h': 'G' };
  assert.match(verify(check, '1h1g').reason, /自玉に王手/);
  assert.equal(verify(check, 'G*5g', 'b', 'G').status, 'valid');
});

test('requires promotion when a piece would have no future move', () => {
  for (const [piece, origin, move, turn] of [
    ['P', '5b', '5b5a', 'b'],
    ['L', '5e', '5e5a', 'b'],
    ['N', '5d', '5d4b', 'b'],
    ['p', '5h', '5h5i', 'w'],
    ['n', '5f', '5f4h', 'w'],
  ]) {
    const pieces = { ...kings, [origin]: piece };
    assert.match(verify(pieces, move, turn).reason, /成りが必要/);
    assert.equal(verify(pieces, move + '+', turn).status, 'valid');
  }
});

test('rejects nifu and dead-rank drops, distinguishing promoted and opposing pawns', () => {
  assert.match(verify({ ...kings, '5e': 'P' }, 'P*5f', 'b', 'P').reason, /二歩/);
  assert.match(verify({ ...kings, '5e': 'p' }, 'P*5f', 'w', 'p').reason, /二歩/);
  assert.equal(verify({ ...kings, '5e': '+P', '5d': 'p' }, 'P*5f', 'b', 'P').status, 'valid');
  for (const [turn, hand, move] of [
    ['b', 'P', 'P*5a'], ['b', 'L', 'L*5a'], ['b', 'N', 'N*5b'],
    ['w', 'p', 'P*5i'], ['w', 'l', 'L*5i'], ['w', 'n', 'N*5h'],
  ]) {
    assert.match(verify(kings, move, turn, hand).reason, /行き所のない升/);
  }
});

test('rejects pawn-drop mate only when the king and non-king captures cannot evade', () => {
  const cage = { '9i': 'K', '5a': 'k', '4a': 'l', '6a': 'l', '4b': 'p', '6b': 'p', '5c': 'G' };
  assert.match(verify(cage, 'P*5b', 'b', 'P').reason, /打ち歩詰め/);
  assert.equal(verify({ ...cage, '5c': null }, 'P*5b', 'b', 'P').status, 'valid');
  assert.equal(verify({ ...cage, '4a': 'g' }, 'P*5b', 'b', 'P').status, 'valid');
  assert.match(verify({ ...cage, '4a': 'g', '3a': 'R' }, 'P*5b', 'b', 'P').reason, /打ち歩詰め/);
  assert.equal(verify({ ...cage, '4a': null }, 'P*5b', 'b', 'P').status, 'valid');
  assert.equal(verify(cage, 'S*5b', 'b', 'S').status, 'valid');
  assert.equal(verify({ ...cage, '5c': 'P', '4c': 'G' }, '5c5b').status, 'valid');
});

test('checks position prerequisites and supports a kingless attacker', () => {
  assert.equal(verify({ '5a': 'k' }, 'G*5b', 'b', 'G').status, 'valid');
  assert.equal(verify({ '5i': 'K' }, '', 'b').status, 'unsupported');
  assert.equal(verify({ ...kings, '5i': 'K' }, '', 'b').status, 'unsupported');
  assert.match(verify({ ...kings, '5a': 'P' }, '').reason, /行き所のない駒/);
  assert.match(verify({ ...kings, '5e': 'P', '5f': 'P' }, '').reason, /二歩/);
  assert.match(verify({ ...kings, '5e': '+R' }, '', 'b', 'Rr').reason, /2 枚/);
  assert.match(verify({ ...kings, '1c': 'R' }, '').reason, /手番ではない側/);
  assert.equal(verify({ ...kings, '9a': 'r' }, '').status, 'valid');
});

test('finds fourfold repetition from board, hands and turn, ignoring the SFEN counter', () => {
  const pieces = { '9i': 'K', '1a': 'k' };
  const cycle = '9i9h 1a1b 9h9i 1b1a ';
  assert.equal(verify(pieces, cycle.repeat(2)).repetitionPly, undefined);
  assert.equal(verify(pieces, cycle.repeat(3)).repetitionPly, 12);
  const continued = verify(pieces, cycle.repeat(3) + '9i8i 1a2a');
  assert.equal(continued.status, 'valid');
  assert.equal(continued.repetitionPly, 12);
});

test('attributes perpetual check to the checking side even when the fourth arrival evades check', () => {
  const cycle = '5b4b 4a5a 4b5b 5a4a ';
  const pieces = { '9i': 'K', '4a': 'k', '5b': 'R' };
  assert.equal(verify(pieces, cycle.repeat(2)).status, 'valid');
  const invalid = verify(pieces, cycle.repeat(3));
  assert.equal(invalid.ply, 12);
  assert.equal(invalid.kind, 'perpetual-check');
  assert.match(invalid.reason, /先手の連続王手の千日手/);
});
