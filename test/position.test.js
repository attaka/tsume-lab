import assert from 'node:assert/strict';
import test from 'node:test';
import { applyMove, formatSfen, parseSfen, replay } from '../position.js';

const board = '4k4/9/4+p4/4P4/9/9/9/9/4K4';
const initialSfen = `${board} b - 23`;

test('SFEN preserves coordinates, ownership and promotion, and normalizes hand order', () => {
  const position = parseSfen(`  ${board} w g2P3pL 23 \n`);
  assert.deepEqual(position.board[0][4], { side: 'w', type: 'K', promoted: false });
  assert.deepEqual(position.board[2][4], { side: 'w', type: 'P', promoted: true });
  assert.equal(position.board[0][0], null);
  assert.equal(position.hands.b.P, 2);
  assert.equal(position.hands.w.P, 3);
  assert.equal(formatSfen(position), `${board} w L2Pg3p 23`);
});

test('replay applies ownership changes, promotion and drops in independent snapshots', () => {
  const { moves, positions } = replay(initialSfen, ' 5d5c+ \n 5a4a\tP*5e ');
  assert.deepEqual(moves, ['5d5c+', '5a4a', 'P*5e']);
  assert.deepEqual(positions.map(formatSfen), [
    initialSfen,
    '4k4/9/4+P4/9/9/9/9/9/4K4 w P 24',
    '5k3/9/4+P4/9/9/9/9/9/4K4 b P 25',
    '5k3/9/4+P4/9/4P4/9/9/9/4K4 w - 26',
  ]);
  assert.deepEqual(replay(initialSfen, ' \n ').positions, [parseSfen(initialSfen)]);
});

test('uses lowercase in SFEN for a promoted piece and captured hand piece of the second player', () => {
  const sfen = '4k4/9/9/9/9/4p4/4+L4/9/4K4 w - 1';
  const position = applyMove(parseSfen(sfen), '5f5g+');
  assert.equal(formatSfen(position), '4k4/9/9/9/9/9/4+p4/9/4K4 b l 2');
});

test('rejects invalid SFEN fields with a reason', () => {
  const invalid = [
    [board, /4項目/u],
    ['9/9 b - 1', /9段/u],
    ['8/9/9/9/9/9/9/9/9 b - 1', /9升/u],
    ['45/9/9/9/9/9/9/9/9 b - 1', /無効な駒または空き升/u],
    ['4+G4/9/9/9/9/9/9/9/9 b - 1', /成駒にできません/u],
    [`${board} x - 1`, /手番/u],
    [`${board} b 0P 1`, /持駒/u],
    [`${board} b 1P 1`, /枚数が無効/u],
    [`${board} b K 1`, /持駒/u],
    [`${board} b 2PP 1`, /重複/u],
    [`${board} b - 0`, /正の整数/u],
    [`${board} b - 9007199254740992`, /正の整数/u],
  ];
  for (const [sfen, reason] of invalid) {
    assert.throws(() => parseSfen(sfen), reason, sfen);
  }
});

test('failed USI input identifies the token and leaves the starting position intact', () => {
  const position = parseSfen(initialSfen);
  assert.throws(() => applyMove(position, 'P*5e'), /持駒/u);
  assert.throws(() => applyMove(position, '5d5d'), /自分の駒/u);
  assert.throws(() => applyMove(position, '5c5d'), /手番側の駒/u);
  assert.throws(() => applyMove(position, '5d5e+'), /成り/u);
  assert.throws(() => applyMove(position, '5d5a'), /玉を取る/u);
  assert.equal(formatSfen(position), initialSfen);

  assert.throws(() => replay(initialSfen, '5d5c+ resign'), /入力の 2 手目「resign」.*形式/u);
  assert.throws(() => replay(initialSfen, '5d5c+ 5a4a P*5c'), /入力の 3 手目「P\*5c」.*駒がある/u);
  assert.throws(() => applyMove(parseSfen(`${board} b - 9007199254740991`), '5d5c+'), /手数が扱える上限/u);
  assert.throws(() => applyMove(parseSfen(`${board} b 9007199254740991P 23`), '5d5c+'), /枚数が扱える上限/u);
});

test('permits synthetic setups without inventory or complete movement checks', () => {
  const sfen = '9/9/9/9/4P4/9/9/9/9 b 20P 1';
  assert.equal(formatSfen(applyMove(parseSfen(sfen), '5e4e')), '9/9/9/9/5P3/9/9/9/9 w 20P 2');
});
